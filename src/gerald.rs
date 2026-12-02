use bevy::prelude::*;
use rand::Rng;

use crate::{
    GameState, LEVEL_BOTTOM, TILE_SIZE,
    collision_grid::CollisionGrid,
    level::{ActiveLevel, intro_only},
    loading::{LoadingAssets, despawn_with},
    player::Player,
    shining_road::{FLEE_SPEED_MULT, Scared},
    stats::{GERALD, GERALD_SPEED, HitCooldown, Hitbox, MoveSpeed, Stompable},
};
use crate::{
    sound::SoundEvent,
    stats::{GERALD_SIGHT_RANGE, Health},
};

const SPRITE_SCALE: f32 = 2.;
const GERALD_SIZE: Vec2 = Vec2::new(32., 32.);
const ARRIVE_DISTANCE: f32 = 4.;

// Copied over from player.rs for gerald_physics()
const GRAVITY: f32 = 1500.; // Less gravity because he's smaller
const MAX_FALL_SPEED: f32 = 1200.;

// Pathfinding Navigation
// Delay to not make him too cracked
const AI_TICK: f32 = 1.0;

// Shouldn't be noticeable
const MAX_WAKE_DISTANCE: f32 = 800.0;


// Pathfinding Navigation
// This section was smooshed into Gerald's code to make him work with the A* node graph
use crate::pathfinding::astar::*;

#[derive(Component, Default)]
pub struct GeraldNavigation {
    pub current_node: Option<IVec2>,
    pub target_node: Option<IVec2>,
    pub path: Path,
    pub next_step: usize,
    pub update_timer: Timer,
}

impl GeraldNavigation {
    fn new() -> GeraldNavigation {
        GeraldNavigation {
            current_node: None,
            target_node: None,
            path: Vec::new(),
            next_step: 1,
            update_timer: Timer::from_seconds(
                AI_TICK,
                TimerMode::Once,
            ),
        }
    }
}

pub fn nearest_node(
    position: Vec2,
    graph: &NodeGraph,
) -> Option<IVec2> {
    // Find the IVec2 key in neighbors that produces the smallest distance to the given position
    graph.neighbors.keys().copied().min_by(|a, b| {
        let a_position = (a.as_vec2() + Vec2::splat(0.5)) * TILE_SIZE;
        let b_position = (b.as_vec2() + Vec2::splat(0.5)) * TILE_SIZE;

        a_position
            .distance_squared(position)
            .total_cmp(&b_position.distance_squared(position))
    })
}

// End of Pathfinding Navigation



#[derive(Component, Default)]
pub struct Gerald {
    pub velocity: Vec2,
    pub grounded: bool,
    pub attack_timer: f32,
    pub last_known: Option<Vec2>,
}

#[derive(Resource)]
struct GeraldSheet {
    sprite_sheet: Handle<Image>,
    layout: Handle<TextureAtlasLayout>,
    damage_sound: Handle<AudioSource>,
}

#[derive(Component, Default, Clone, PartialEq, Eq)]
pub enum GeraldState {
    #[default]
    Idle,
    Patrol,
    Chase,
    Attack,
}

#[derive(Component, Default)]
pub enum GeraldDirection {
    #[default]
    Front,
    Right,
    Back,
    Left,
}

#[derive(Component)]
pub struct GeraldPatrol {
    pub distance_remaining: f32,
    pub direction: f32,
}

pub struct GeraldPlugin;
impl Plugin for GeraldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_gerald)
            .add_systems(
                OnEnter(GameState::Playing),
                (
                    spawn_gerald.run_if(intro_only),
                    spawn_level_geralds.run_if(not(intro_only)),
                ),
            )
            .add_systems(Update, (/*gerald_state_change,*/ update_gerald_sprite))
            .add_systems(
                // Certain functions should be in FixedUpdate, especially physics and movement related ones
                FixedUpdate,
                (
                    gerald_physics, // Do physics first to hopefully avoid missing collisions
                    gerald_decision_tree,
                    gerald_ai,
                )
                    .chain(), // .chain() enforces the order, so .before(gerald_ai) on gerald_decision_tree is no longer needed
            )
            .add_systems(OnExit(GameState::Playing), despawn_with::<Gerald>);
    }
}

fn load_gerald(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut loading_assets: ResMut<LoadingAssets>,
    mut texture_atlas_layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let sprite_sheet: Handle<Image> = asset_server.load("enemy/gerald_idle_sheet.png");

    let layout = TextureAtlasLayout::from_grid(
        UVec2::new(32, 32), // Frame dimensions
        4,                  // Columns
        1,                  // Rows
        None,
        None,
    );
    let layout = texture_atlas_layouts.add(layout);

    loading_assets.0.push(sprite_sheet.clone().untyped());

    let damage_sound: Handle<AudioSource> =
    asset_server.load("sounds/gerald/Gerald-damage.ogg");
    loading_assets.0.push(damage_sound.clone().untyped());

    commands.insert_resource(GeraldSheet {
        sprite_sheet,
        layout,
        damage_sound,
    });
}

fn spawn_gerald(mut commands: Commands, sheet: Res<GeraldSheet>) {
    // What location he spawns at. It's currently hard-coded so he spawns 128 units away on x and drops onto the floor.
    let pos = Vec2::new(128., (LEVEL_BOTTOM + TILE_SIZE + GERALD_SIZE.y / 2.) + 320.);
    spawn_gerald_at(&mut commands, &sheet, pos);
}

// Procedural level: one or two per room, standing on the floor
fn spawn_level_geralds(mut commands: Commands, sheet: Res<GeraldSheet>, active: Res<ActiveLevel>) {
    for spawn in &active.enemies.geralds {
        let tile = spawn.tile.as_vec2();
        // Feet on top of the floor tile below him, plus a pixel so gravity settles him
        let pos = Vec2::new(
            (tile.x + 0.5) * TILE_SIZE,
            tile.y * TILE_SIZE + GERALD_SIZE.y / 2. + 1.,
        );
        spawn_gerald_at(&mut commands, &sheet, pos);
    }
}

fn spawn_gerald_at(commands: &mut Commands, sheet: &GeraldSheet, pos: Vec2) {
    commands.spawn((
        Sprite::from_atlas_image(
            sheet.sprite_sheet.clone(),
            TextureAtlas {
                layout: sheet.layout.clone(),
                index: 1,
            },
        ),
        crate::combat::EnemyHurtSound(sheet.damage_sound.clone()),
        Transform::from_translation(pos.extend(2.)).with_scale(Vec3::splat(SPRITE_SCALE)),
        Gerald::default(),

        // Pathfinding Navigation
        GeraldNavigation::new(),

        GERALD.bundle(),
        Hitbox(GERALD_SIZE),
        HitCooldown::default(),
        GeraldDirection::default(),
        GeraldPatrol {
            distance_remaining: 0.,
            direction: 1.,
        },
        GeraldState::default(),
        Stompable,
    ));
}

fn update_gerald_sprite(mut query: Query<(&GeraldDirection, &mut Sprite)>) {
    for (state, mut sprite) in &mut query {
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = match state {
                GeraldDirection::Front => 0,
                GeraldDirection::Right => 1,
                GeraldDirection::Back => 2,
                GeraldDirection::Left => 3,
            };
        }
    }
}

fn gerald_physics(
    time: Res<Time>,
    mut geralds: Query<(&mut Transform, &mut Gerald)>,
    grid: Res<CollisionGrid>,
) { 
    let dt = time.delta_secs().min(1. / 30.);

    for (mut tf, mut gerald) in &mut geralds {
        gerald.grounded = false;

        // Apply gravity
        gerald.velocity.y = (gerald.velocity.y - GRAVITY * dt).max(-MAX_FALL_SPEED);

        // Apply velocity for current update frame
        tf.translation.y += gerald.velocity.y * dt;

        // Collision with tiles for just gravity
        // FOR EVERY BRICK, if gerald is.. penetrating it, then stop him
        for brick in grid.near(tf.translation.truncate(), GERALD_SIZE) {
            let (pen, push) = penetration(tf.translation, brick.extend(0.));
            if pen.x > 0.01 && pen.y > 0.01 {
                tf.translation.y += pen.y * push.y;
                gerald.velocity.y = 0.;

                // Handle setting gerald grounded when pushing him up
                if push.y > 0. {
                    gerald.grounded = true;
                }
            }
        }
    }
}

fn penetration(gerald: Vec3, tile: Vec3) -> (Vec2, Vec2) {
    let d = (gerald - tile).truncate();
    let pen = (GERALD_SIZE + Vec2::splat(TILE_SIZE)) / 2. - d.abs();
    (pen, d.signum())
}

fn gerald_ai(
    time: Res<Time>,
    active: Res<ActiveLevel>,
    node_graph: Res<NodeGraph>,
    player: Single<&Transform, With<Player>>,
    mut geralds: Query<
        (
            &mut Transform,
            &mut Gerald,
            &mut GeraldDirection,
            &mut GeraldPatrol,
            &GeraldState,
            Has<Scared>,
            &mut GeraldNavigation,
        ),
        Without<Player>,
    >,
    grid: Res<CollisionGrid>,
) {


    let dt = time.delta_secs().min(1. / 30.);

    for (mut tf, mut gerald, mut direction, mut patrol, state, scared, mut navigation) in &mut geralds {

        // Not even do anything if not within a range of the palyer
        let player_position = player.translation.truncate();
        if player_position.distance(tf.translation.truncate()) > MAX_WAKE_DISTANCE {
            continue;
        }

        // Tick for update delay
        navigation.update_timer.tick(time.delta());

        // Shining Road: a scared Gerald runs away from the player and does nothing else
        if scared {
            let away = (tf.translation.x - player.translation.x).signum();
            gerald.velocity.x = away * GERALD_SPEED * FLEE_SPEED_MULT;
            *direction = if away > 0. {
                GeraldDirection::Right
            } else {
                GeraldDirection::Left
            };

            tf.translation.x += gerald.velocity.x * dt;

            // Same collision check as the other states
            for brick in grid.near(tf.translation.truncate(), GERALD_SIZE) {
                let (pen, push) = penetration(tf.translation, brick.extend(0.));
                if pen.x > 0.01 && pen.y > 0.01 {
                    tf.translation.x += pen.x * push.x;
                    gerald.velocity.x = 0.;
                }
            }

            // Don't run out of the level
            let half_w = GERALD_SIZE.x / 2.;
            tf.translation.x = tf.translation.x.clamp(
                active.bounds_min.x + half_w,
                active.bounds_max.x - half_w,
            );
            continue;
        }

        // Pathfinding Navigation: Set current node and current target node
        navigation.current_node = nearest_node(tf.translation.truncate(), &node_graph);
        // Get node CLOSEST to the last known location thing
        navigation.target_node = gerald.last_known.and_then(|position| {
            nearest_node(position, &node_graph)
        });


        match *state {
            // Idle - Gerald wil stand still. Unlikely that he ever has to go into this state.
            GeraldState::Idle => {
                //gerald.velocity = Vec2::ZERO;
                *direction = GeraldDirection::Front;
            }
            // Patrol - Gerald walks back and forth a random amount of blocks.
            // Collison detection not implemented yet, but Gerald will avoid face-planting into the walls
            GeraldState::Patrol => {
                // Regenerates the patrol with a new distance
                if patrol.distance_remaining <= 0. {
                    patrol.direction *= -1.;
                    let mut rng = rand::thread_rng();

                    // Gets a random distance between 2 and 8 tiles.
                    patrol.distance_remaining = rng.gen_range(2.0..=8.0) * TILE_SIZE as f32;
                }

                if patrol.direction > 0. {
                    *direction = GeraldDirection::Right;
                } else {
                    *direction = GeraldDirection::Left;
                }

                let movement = (GERALD_SPEED * dt).min(patrol.distance_remaining);

                gerald.velocity.x = patrol.direction * GERALD_SPEED;
                tf.translation.x += patrol.direction * movement;
                patrol.distance_remaining -= movement;

                // Messy collision check copy-pasted from gerald_physics()
                for brick in grid.near(tf.translation.truncate(), GERALD_SIZE) {
                    let (pen, push) = penetration(tf.translation, brick.extend(0.));
                    if pen.x > 0.01 && pen.y > 0.01 {
                        tf.translation.x += pen.x * push.x;
                        gerald.velocity.x = 0.;
                    }
                }
            }

            // Updated for Pathfinding Navigation
            // Chase
            GeraldState::Chase => {
                let Some(current_node) = navigation.current_node else {
                    continue;
                };
                let Some(target_node) = navigation.target_node else {
                    continue;
                };

                // Set navigation path
                if navigation.path.is_empty()
                    || navigation.update_timer.is_finished()
                {
                    navigation.path = astar_path(current_node, target_node, &node_graph).unwrap_or_default();
                    navigation.next_step = 1;
                    navigation.update_timer.reset();
                }

                // Find curent position in path
                if let Some(step) = navigation.path.iter().position(|node| *node == current_node) {
                    navigation.next_step = step + 1;
                }

                // Get the next node in the path
                let Some(&next_node) = navigation.path.get(navigation.next_step) else {
                    gerald.velocity.x = 0.;
                    continue;
                };

                // Deal with how he's supposed to travel to the next node that was just found
                let traversal_type =
                    node_graph.neighbors.get(&current_node).and_then(|neighbors| {
                        neighbors.iter().find(|Neighbor {position: node, traversal_cost: _, traversal_type: _}| *node == next_node)
                    })
                    .map(|Neighbor {position:_, traversal_cost:_, traversal_type}| *traversal_type).unwrap_or(TraversalType::Walk);

                // Basically, from the current node, find the node inside the node_graph resource where
                // the node == the next node and return the traversal OR just Walk in case....

                // Get world coordinates from the grid position
                let next_position = (next_node.as_vec2() + Vec2::splat(0.5)) * TILE_SIZE;

                let horizontal_direction = (next_position.x - tf.translation.x).signum();

                // Handle jumping for just 1 block, mathematically speaking
                // The velocity.y set to 340 should limit him, just ignore how he'll try to get to you forever
                if traversal_type == TraversalType::Jump && gerald.grounded {
                    gerald.velocity.y = 340.;
                    gerald.grounded = false;
                }

                // Set velocity to head towards the node
                gerald.velocity.x = horizontal_direction * GERALD_SPEED * 1.5;

                // Ensure he isn't moving backwards
                if horizontal_direction >= 0. {
                    *direction = GeraldDirection::Right;
                } else {
                    *direction = GeraldDirection::Left;
                }

                tf.translation.x += gerald.velocity.x * dt;

                // Horizontal collision handling
                for brick in grid.near(tf.translation.truncate(), GERALD_SIZE) {
                    let (pen, push) = penetration(
                        tf.translation,
                        brick.extend(0.),
                    );

                    if pen.x > 0.01 && pen.y > 0.01 {
                        tf.translation.x += pen.x * push.x;
                        gerald.velocity.x = 0.;
                    }
                }
            }

            // Attack - Gerald will attack the player. riveting news.
            // He'll also spin in circles which looks funny but will more likely than not be completely temporary.
            GeraldState::Attack => {
                let distance = player.translation.x - tf.translation.x;
                //gerald.velocity.x = 0.;
                // ^ commented out to let collision detection manage setting velocity to 0

                gerald.attack_timer += dt;

                if gerald.attack_timer >= 0.08 {
                    gerald.attack_timer = 0.;

                    *direction = match *direction {
                        GeraldDirection::Front => GeraldDirection::Right,
                        GeraldDirection::Right => GeraldDirection::Back,
                        GeraldDirection::Back => GeraldDirection::Left,
                        GeraldDirection::Left => GeraldDirection::Front,
                    };
                }
            }
        }
    }
}

// // Temporary state changing for demo
// fn gerald_state_change(
//     keyboard: Res<ButtonInput<KeyCode>>,
//     mut geralds: Query<&mut GeraldState>,
// ) {
//     let next = if keyboard.just_pressed(KeyCode::KeyU) {
//         GeraldState::Idle
//     } else if keyboard.just_pressed(KeyCode::KeyI) {
//         GeraldState::Patrol
//     } else if keyboard.just_pressed(KeyCode::KeyO) {
//         GeraldState::Chase
//     } else if keyboard.just_pressed(KeyCode::KeyP) {
//         GeraldState::Attack
//     } else {
//         return;
//     };

//     // Debug keys apply to every Gerald at once
//     for mut state in &mut geralds {
//         *state = next.clone();
//     }
// }

fn gerald_decision_tree(
    mut sounds: MessageReader<SoundEvent>,
    player: Single<(&Transform, &Health), With<Player>>,
    mut geralds: Query<(&Transform, &mut Gerald, &mut GeraldState), Without<Player>>,
) {
    let (player_tf, player_health) = player.into_inner();
    let player_pos = player_tf.translation.truncate();
    let player_alive = player_health.current > 0.;

    // Messages can only be read once, so collect them and let every Gerald check the same list
    let sounds: Vec<_> = sounds.read().map(|sound| (sound.pos, sound.kind.loudness())).collect();

    for (tf, mut gerald, mut state) in &mut geralds {
        let pos = tf.translation.truncate();

        let heard = sounds
            .iter()
            .filter(|(sound_pos, loudness)| sound_pos.distance(pos) <= *loudness)
            .last()
            .map(|(sound_pos, _)| *sound_pos)
            .filter(|_| player_alive);
        let sees_player = player_alive && player_pos.distance(pos) <= GERALD_SIGHT_RANGE;

        let spotted = if sees_player { Some(player_pos) } else { heard };
        if spotted.is_some() {
            gerald.last_known = spotted;
        }

        let next = match *state {
            GeraldState::Idle | GeraldState::Patrol if spotted.is_some() => Some(GeraldState::Chase),
            GeraldState::Chase => {
                let target = *gerald.last_known.get_or_insert(player_pos);
                let reached = (target.x - pos.x).abs() <= ARRIVE_DISTANCE;
                if !player_alive || (reached && !sees_player) {
                    gerald.last_known = None;
                    Some(GeraldState::Patrol)
                } else {
                    None
                }
            }
            _ => None,
        };

        if let Some(next) = next {
            *state = next;
        }
    }
}
