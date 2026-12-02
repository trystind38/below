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
const FRAME_SIZE: u32 = 32;
const FRAME_COUNT: u32 = 15;
const BOSS_SIZE: Vec2 = Vec2::new(40., 56.);
const BOSS_SPEED: Vec2 = Vec2::new(250., 200.);

const OVERHEAD_RANGE: f32 = TILE_SIZE;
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
const SIDE_EYE: Vec2 = Vec2::new(6., 2.);
const FRONT_EYE: Vec2 = Vec2::new(0., 2.);

const WALK_FRAME: usize = 0;
const SIDE_SHOOT_FRAME: usize = 7;
const FRONT_SHOOT_FRAME: usize = 11;
const SHOOT_FRAME_ENDS: [f32; 4] = [0.15, WINDUP_TIME, 0.4, SHOT_TIME];
const WALK_FRAME_DISTANCE: f32 = 9.;

#[derive(Clone, Copy)]
pub struct Heard {
    pub pos: Vec2,
    pub at: f32,
}

#[derive(Clone, Copy)]
pub struct Shot {
    pub elapsed: f32,
    pub overhead: bool,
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
    walking: bool,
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
    let image: Handle<Image> = asset_server.load("enemy/amoog_sheet.png");
    let fireball: Handle<Image> = asset_server.load("enemy/fireball.png");
    loading_assets.0.push(image.clone().untyped());
    loading_assets.0.push(fireball.clone().untyped());

    let layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(FRAME_SIZE),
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
    let pos2 = Vec2::new(
        (ARENA_LEFT + 16) as f32 * TILE_SIZE,
        TILE_SIZE + BOSS_SIZE.y / 2. + 2. * TILE_SIZE,
    );
    spawn_boss_at(commands, sheet, pos2);
    let pos3 = Vec2::new(
        (ARENA_LEFT + 17) as f32 * TILE_SIZE,
        TILE_SIZE + BOSS_SIZE.y / 2. + 3. * TILE_SIZE,
    );
    spawn_boss_at(commands, sheet, pos3);

}

fn spawn_boss_at(commands: &mut Commands, sheet: &BossSheet, pos: Vec2) {
    commands.spawn((
        Sprite::from_atlas_image(
            sheet.image.clone(),
            TextureAtlas {
                layout: sheet.layout.clone(),
                index: WALK_FRAME,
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

fn overhead(pos: Vec2, target: Vec2) -> bool {
    target.y - pos.y > BOSS_SIZE.y / 2. && (target.x - pos.x).abs() <= OVERHEAD_RANGE
}

// Bounces around the arena like a screensaver
fn boss_movement(
    time: Res<Time>,
    active: Res<ActiveLevel>,
    mut bosses: Query<(&mut Transform, &mut Boss)>,
) {
    let dt = time.delta_secs();
    let half = BOSS_SIZE / 2.;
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
        let pos = tf.translation.truncate();

        if let Some(mut shot) = boss.shot {
            shot.elapsed += dt;
            if !shot.fired && shot.elapsed >= WINDUP_TIME {
                shot.fired = true;
                let eye = if shot.overhead {
                    FRONT_EYE
                } else {
                    SIDE_EYE * Vec2::new(boss.facing, 1.)
                };
                if let Some(heard) = boss.heard {
                    let from = pos + eye;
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
            continue;
        }

        // Shoots whenever it has a recent fix on the player
        let Some(heard) = boss.heard.filter(|heard| now - heard.at <= MEMORY_TIME) else {
            continue;
        };
        if boss.fire_cooldown <= 0. {
            boss.shot = Some(Shot {
                elapsed: -rand::thread_rng().gen_range(0.0..=MAX_WINDUP_DELAY),
                overhead: overhead(pos, heard.pos),
                fired: false,
            });
            boss.fire_cooldown = FIRE_COOLDOWN;
        }
    }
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
        let walking = boss.shot.is_none();
        if walking != anim.walking {
            anim.walking = walking;
            anim.timer = 0.;
            anim.frame = 0;
        }

        let index = if let Some(shot) = boss.shot {
            let frame = SHOOT_FRAME_ENDS
                .iter()
                .position(|end| shot.elapsed < *end)
                .unwrap_or(SHOOT_FRAME_ENDS.len() - 1);
            if shot.overhead {
                FRONT_SHOOT_FRAME + frame
            } else {
                SIDE_SHOOT_FRAME + frame
            }
        } else {
            anim.timer += boss.velocity.x.abs() * dt;
            while anim.timer >= WALK_FRAME_DISTANCE {
                anim.timer -= WALK_FRAME_DISTANCE;
                anim.frame = (anim.frame + 1) % 4;
            }
            WALK_FRAME + anim.frame
        };

        let overhead = boss.shot.is_some_and(|shot| shot.overhead);
        sprite.flip_x = boss.facing < 0. && !overhead;
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = index;
        }
    }
}