use bevy::prelude::*;
use rand::Rng;

use crate::{
    GameState, TILE_SIZE,
    boss_level::{ARENA_LEFT, is_boss_level, lock_tiles},
    flytrap::{FIREBALL_GRAVITY, Fireball},
    level::{ActiveLevel, Brick},
    loading::{LoadingAssets, despawn_with},
    player::{PLAYER_SIZE, Player},
    sound::{SoundEvent, SoundKind},
    stats::{AMOOG, Health, HitCooldown, Hitbox},
};

const SPRITE_SCALE: f32 = 2.;
const FRAME_SIZE: UVec2 = UVec2::new(88, 64);
const FRAME_COUNT: u32 = 12;
const BOSS_SIZE: Vec2 = Vec2::new(120., 72.);
const SWIM_SIZE: Vec2 = Vec2::new(160., 100.);
const BOSS_SPEED: Vec2 = Vec2::new(250., 200.);

const MEMORY_TIME: f32 = 4.;
const VELOCITY_WINDOW: f32 = 1.;
const MIN_SOUND_GAP: f32 = 0.15;
const MAX_LEAD_TIME: f32 = 1.5;

const FIRE_COOLDOWN: f32 = 0.8;
const WINDUP_TIME: f32 = 0.3;
const MAX_WINDUP_DELAY: f32 = 0.5; 
const SHOT_TIME: f32 = 0.55;
const FIREBALL_SPEED: f32 = 400.;
const MIN_FLIGHT_TIME: f32 = 0.35;
const MAX_FLIGHT_TIME: f32 = 1.2;
const FIREBALL_DRAW_SIZE: Vec2 = Vec2::new(24., 24.);
const LURE: Vec2 = Vec2::new(71., 27.);
const LURE_FLARE: f32 = 0.6;

const SWIM_FRAME: usize = 0;
const SWIM_FRAMES: usize = 8;
const SWIM_FRAME_TIME: f32 = 0.11;
const SHOOT_FRAME: usize = 8;
const SHOOT_FRAME_ENDS: [f32; 4] = [0.15, WINDUP_TIME, 0.4, SHOT_TIME];

#[derive(Clone, Copy)]
pub struct Heard {
    pub pos: Vec2,
    pub at: f32,
}

#[derive(Clone, Copy)]
pub struct Shot {
    pub elapsed: f32,
    fired: bool,
}

#[derive(Component, Default)]
pub struct Boss {
    pub velocity: Vec2,
    pub facing: f32,
    pub heard: Option<Heard>,
    pub heard_speed: f32,
    pub shot: Option<Shot>,
    fire_cooldown: f32,
}

#[derive(Component, Default)]
struct BossAnimation {
    swimming: bool,
    timer: f32,
    frame: usize,
}

#[derive(Resource)]
pub struct BossSheet {
    image: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    fireball: Handle<Image>,
}

pub struct BossPlugin;
impl Plugin for BossPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_boss)
            .add_systems(
                FixedUpdate,
                (boss_listen, boss_movement, boss_shoot)
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(Update, animate_boss.run_if(in_state(GameState::Playing)))
            .add_systems(Update, check_boss_defeated.run_if(in_state(GameState::Playing)))
            .add_systems(OnExit(GameState::Playing), despawn_with::<Boss>);
    }
}

fn load_boss(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut loading_assets: ResMut<LoadingAssets>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let image: Handle<Image> = asset_server.load("enemy/angler_sheet.png");
    let fireball: Handle<Image> = asset_server.load("enemy/fireball.png");
    loading_assets.0.push(image.clone().untyped());
    loading_assets.0.push(fireball.clone().untyped());

    let layout = layouts.add(TextureAtlasLayout::from_grid(
        FRAME_SIZE,
        FRAME_COUNT,
        1,
        None,
        None,
    ));

    commands.insert_resource(BossSheet {
        image,
        layout,
        fireball,
    });
}

fn on_boss_level(active: Res<ActiveLevel>) -> bool {
    is_boss_level(&active)
}

pub fn spawn_boss(commands: &mut Commands, sheet: &BossSheet) {
    let pos = Vec2::new(
        (ARENA_LEFT + 15) as f32 * TILE_SIZE,
        TILE_SIZE + BOSS_SIZE.y / 2. + 1.* TILE_SIZE,
    );
    spawn_boss_at(commands, sheet, pos);
}

fn spawn_boss_at(commands: &mut Commands, sheet: &BossSheet, pos: Vec2) {
    commands.spawn((
        Sprite::from_atlas_image(
            sheet.image.clone(),
            TextureAtlas {
                layout: sheet.layout.clone(),
                index: SWIM_FRAME,
            },
        ),
        Transform::from_translation(pos.extend(2.)).with_scale(Vec3::splat(SPRITE_SCALE)),
        Boss {
            facing: 1.,
            velocity: BOSS_SPEED,
            ..default()
        },
        BossAnimation::default(),
        AMOOG.bundle(),
        Hitbox(BOSS_SIZE),
        HitCooldown::default(),
    ));
}

// The boss tracks the player by sound
fn boss_listen(
    time: Res<Time>,
    mut sounds: MessageReader<SoundEvent>,
    player: Single<(&Transform, &Health), With<Player>>,
    mut bosses: Query<(&Transform, &mut Boss)>,
) {
    let now = time.elapsed_secs();
    let (player_tf, health) = *player;
    if health.current <= 0.0{
        return;
    }

    for (tf, mut boss) in &mut bosses {
        hear(&mut boss, player_tf.translation.truncate(), now);
    }   
}

fn hear(boss: &mut Boss, pos: Vec2, now: f32) {
    if let Some(last) = boss.heard {
        let gap = now - last.at;
        if gap > VELOCITY_WINDOW {
            boss.heard_speed = 0.;
        } else if gap >= MIN_SOUND_GAP {
            boss.heard_speed = (pos.x - last.pos.x) / gap;
        }
    }
    boss.heard = Some(Heard { pos, at: now });
}

fn body_position(sound: &SoundEvent) -> Vec2 {
    // Steps and landings are heard at the player's feet
    if matches!(sound.kind, SoundKind::Step | SoundKind::Land) {
        sound.pos + Vec2::Y * PLAYER_SIZE.y / 2.
    } else {
        sound.pos
    }
}

// Bounces around the arena like a screensaver
fn boss_movement(
    time: Res<Time>,
    active: Res<ActiveLevel>,
    mut bosses: Query<(&mut Transform, &mut Boss)>,
) {
    let dt = time.delta_secs();
    let half = SWIM_SIZE / 2.;
    let min = Vec2::new(ARENA_LEFT as f32 * TILE_SIZE, TILE_SIZE) + half;
    let max = active.bounds_max - Vec2::splat(TILE_SIZE) - half;

    for (mut tf, mut boss) in &mut bosses {
        tf.translation.x += boss.velocity.x * dt;
        tf.translation.y += boss.velocity.y * dt;

        if tf.translation.x < min.x {
            tf.translation.x = min.x;
            boss.velocity.x = boss.velocity.x.abs();
        } else if tf.translation.x > max.x {
            tf.translation.x = max.x;
            boss.velocity.x = -boss.velocity.x.abs();
        }

        if tf.translation.y < min.y {
            tf.translation.y = min.y;
            boss.velocity.y = boss.velocity.y.abs();
        } else if tf.translation.y > max.y {
            tf.translation.y = max.y;
            boss.velocity.y = -boss.velocity.y.abs();
        }

        if boss.velocity.x != 0. {
            boss.facing = boss.velocity.x.signum();
        }
    }
}

fn check_boss_defeated(
    active: Res<ActiveLevel>,
    bosses: Query<&Health, With<Boss>>,
    bricks: Query<&Transform, With<Brick>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if !is_boss_level(&active){
        return;
        
    }
    let door = lock_tiles()[0]; //first door tile
    let sealed = bricks.iter().any(|t| t.translation.truncate() == door);
    if sealed && bosses.iter().all(|h| h.current <= 0.0) {
        next_state.set(GameState::Win);
    }

}

fn boss_shoot(
    mut commands: Commands,
    time: Res<Time>,
    sheet: Res<BossSheet>,
    mut bosses: Query<(&Transform, &mut Boss)>,
) {
    let dt = time.delta_secs();
    let now = time.elapsed_secs();

    for (tf, mut boss) in &mut bosses {
        boss.fire_cooldown = (boss.fire_cooldown - dt).max(0.);

        if let Some(mut shot) = boss.shot {
            shot.elapsed += dt;
            if !shot.fired && shot.elapsed >= WINDUP_TIME {
                shot.fired = true;
                if let Some(heard) = boss.heard {
                    let from = lure_position(tf, &boss);
                    commands.spawn((
                        Sprite {
                            image: sheet.fireball.clone(),
                            custom_size: Some(FIREBALL_DRAW_SIZE),
                            ..default()
                        },
                        Transform::from_translation(from.extend(3.)),
                        Fireball {
                            vel: aim(heard, boss.heard_speed, from, now, dt),
                        },
                    ));
                }
            }
            boss.shot = (shot.elapsed < SHOT_TIME).then_some(shot);
            if boss.shot.is_none() {
                boss.fire_cooldown = FIRE_COOLDOWN;
            }
            continue;
        }

        // Shoots whenever it has a recent fix on the player
        if boss.heard.filter(|heard| now - heard.at <= MEMORY_TIME).is_none() {
            continue;
        }
        if boss.fire_cooldown <= 0. {
            boss.shot = Some(Shot {
                elapsed: -rand::thread_rng().gen_range(0.0..=MAX_WINDUP_DELAY),
                fired: false,
            });
        }
    }
}

pub fn lure_position(tf: &Transform, boss: &Boss) -> Vec2 {
    tf.translation.truncate() + LURE * Vec2::new(boss.facing, 1.)
}

pub fn lure_flare(boss: &Boss) -> f32 {
    let Some(shot) = boss.shot else {
        return 1.;
    };
    let charge = if shot.elapsed < WINDUP_TIME {
        shot.elapsed / WINDUP_TIME
    } else {
        1. - (shot.elapsed - WINDUP_TIME) / (SHOT_TIME - WINDUP_TIME)
    };
    1. + LURE_FLARE * charge.clamp(0., 1.)
}

fn aim(heard: Heard, heard_speed: f32, from: Vec2, now: f32, dt: f32) -> Vec2 {
    let since = now - heard.at;
    let estimate = heard.pos + Vec2::X * heard_speed * since.min(MAX_LEAD_TIME);
    let flight =
        (estimate.distance(from) / FIREBALL_SPEED).clamp(MIN_FLIGHT_TIME, MAX_FLIGHT_TIME);
    let flight = (flight / dt).ceil() * dt;
    let lead = (since + flight).min(MAX_LEAD_TIME);
    let target = heard.pos + Vec2::X * heard_speed * lead;
    launch_velocity(target - from, flight, dt)
}

// Solved for move_fireballs' fixed step (velocity, then position), so it lands exactly on target
fn launch_velocity(offset: Vec2, flight: f32, dt: f32) -> Vec2 {
    Vec2::new(
        offset.x / flight,
        offset.y / flight + FIREBALL_GRAVITY * (flight + dt) / 2.,
    )
}

fn animate_boss(
    time: Res<Time>,
    mut bosses: Query<(&Boss, &mut BossAnimation, &mut Sprite)>,
) {
    let dt = time.delta_secs();

    for (boss, mut anim, mut sprite) in &mut bosses {
        let swimming = boss.shot.is_none();
        if swimming != anim.swimming {
            anim.swimming = swimming;
            anim.timer = 0.;
            anim.frame = 0;
        }

        let index = if let Some(shot) = boss.shot {
            let frame = SHOOT_FRAME_ENDS
                .iter()
                .position(|end| shot.elapsed < *end)
                .unwrap_or(SHOOT_FRAME_ENDS.len() - 1);
            SHOOT_FRAME + frame
        } else {
            anim.timer += dt;
            while anim.timer >= SWIM_FRAME_TIME {
                anim.timer -= SWIM_FRAME_TIME;
                anim.frame = (anim.frame + 1) % SWIM_FRAMES;
            }
            SWIM_FRAME + anim.frame
        };

        sprite.flip_x = boss.facing < 0.;
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = index;
        }
    }
}