use bevy::prelude::*;
use rand::{Rng, SeedableRng, rngs::StdRng};

use crate::{
    GameState,
    LEVEL_H, LEVEL_LEN, TILE_SIZE, WIN_H, WIN_W,
    level_progress::{CurrentLevel, LevelId},
    loading::{LoadingAssets, despawn_with},
};

use crate::{
    LEVEL_BOTTOM, LEVEL_LEFT, LEVEL_RIGHT, LEVEL_TOP,
    player::PLAYER_SIZE,
    proc_gen::{
        dungeon_generation::{DungeonLayout, generate_dungeon},
        enemy_placement::{EnemySpawns, place_enemies, place_orbs},
        room_generation::{DungeonSpecs, LEVEL_TWO, Room, RoomMap, RoomPreview, TileType},
    },
    pathfinding::{
        astar::NodeGraph,
        node_graph::{NavNodeVisual, generate_node_graph},
    }
};

#[derive(Component)]
pub struct Brick;

#[derive(Component)]
pub struct Background;

// Wall tile drawn for looks only: fully surrounded by other walls, so it has no Brick/collision
#[derive(Component)]
pub struct BuriedTile;

#[derive(Resource)]
pub struct BackgroundImage(Handle<Image>);
#[derive(Resource)]
pub struct BrickImage(Handle<Image>);

#[derive(Resource)]
pub struct LevelTwoArt {
    mossy: Handle<Image>,
    mineral: Handle<Image>,
}

// Longest run of hidden wall tiles drawn as a single sprite
const MAX_STRIP: usize = 16;

pub const LEVEL_TWO_BACKGROUND: Color = Color::srgb(0.13, 0.21, 0.16);

impl LevelTwoArt {
    pub fn wall_sprite(&self, has_mineral: bool) -> Sprite {
        let (image, color) = if has_mineral {
            (self.mineral.clone(), Color::srgb_u8(170, 184, 174))
        } else {
            (self.mossy.clone(), Color::WHITE)
        };

        Sprite {
            image,
            color,
            custom_size: Some(Vec2::splat(TILE_SIZE)),
            ..default()
        }
    }
}

#[derive(Resource)]
pub struct ActiveLevel {
    pub map: Option<RoomMap>,
    pub spawn: Vec2,
    pub bounds_min: Vec2,
    pub bounds_max: Vec2,
    pub enemies: EnemySpawns,
    pub lamps: Vec<Vec2>,
    pub orbs: Vec<Vec2>,
}

pub struct LevelPlugin;
impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app
            .init_resource::<NodeGraph>()
            .add_systems(Startup, load_level)
            .add_systems(OnEnter(GameState::Playing), (setup_level, generate_node_graph).chain())
            .add_systems(
                OnExit(GameState::Playing),
                (
                    despawn_with::<Brick>,
                    despawn_with::<BuriedTile>,
                    despawn_with::<Background>,
                    despawn_with::<NavNodeVisual>,
                ),
            );
    }
}

fn load_level(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut loading_assets: ResMut<LoadingAssets>,
) {
    let bg_texture_handle = asset_server.load("backgrounds/noisey_background1.png");

    loading_assets.0.push(bg_texture_handle.clone().untyped());
    commands.insert_resource(BackgroundImage(bg_texture_handle));

    let brick_image_handle: Handle<Image> = asset_server.load("tiles/rocky_stone_cold_16x16.png");
    loading_assets.0.push(brick_image_handle.clone().untyped());

    commands.insert_resource(BrickImage(brick_image_handle));
        let mossy: Handle<Image> = asset_server.load("tiles/rocky_stone_mossy_16x16.png");
    let mineral: Handle<Image> = asset_server.load("tiles/rocky_stone_colorable_16x16.png");

    loading_assets.0.push(mossy.clone().untyped());
    loading_assets.0.push(mineral.clone().untyped());

    commands.insert_resource(LevelTwoArt { mossy, mineral });
}

pub fn place_minerals(map: &RoomMap, seed: u64) -> Vec<bool> {
    let mut minerals = vec![false; map.tiles.len()];
    let mut rng = StdRng::seed_from_u64(seed);

    for y in 1..map.height.saturating_sub(1) {
        for x in 0..map.width.saturating_sub(2) {
            let start = y * map.width + x;
            let next = start + 1;

            if minerals[start] || minerals[next]
                || !matches!(map.tiles[start], TileType::Wall)
                || !matches!(map.tiles[next], TileType::Wall)
            {
                continue;
            }

            if rng.gen_bool(0.02) {
                minerals[start] = true;
                minerals[next] = true;

                if rng.gen_bool(0.5) {
                    let end_y = if rng.gen_bool(0.5) { y + 1 } else { y - 1 };
                    let end = end_y * map.width + x + 2;

                    if matches!(map.tiles[end], TileType::Wall) {
                        minerals[end] = true;
                    }
                }
            }
        }
    }
    minerals
}


pub fn setup_level(
    mut commands: Commands,
    background_image: Res<BackgroundImage>,
    brick_image: Res<BrickImage>,
    active: Res<ActiveLevel>,
    level_two_art: Res<LevelTwoArt>,
    current_level: Res<CurrentLevel>,
) {
    if let Some(map) = &active.map {
        let size = active.bounds_max - active.bounds_min;
        let center = (active.bounds_min + active.bounds_max) / 2.;

        let is_level_two = current_level.0 == LevelId::Two;
        let (background, minerals) = if is_level_two {
            (LEVEL_TWO_BACKGROUND, place_minerals(map, LEVEL_TWO.seed))
        } else {
            (Color::srgb(0.15, 0.20, 0.25), Vec::new())
        };

        commands.spawn((
            Sprite {
                color: background,
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(center.x, center.y, -1.),
            Background,
        ));

        let wall_sprite = |index: usize| {
            if is_level_two {
                level_two_art.wall_sprite(minerals[index])
            } else {
                Sprite {
                    image: brick_image.0.clone(),
                    custom_size: Some(Vec2::splat(TILE_SIZE)),
                    ..default()
                }
            }
        };

        for y in 0..map.height {
            let mut x = 0;
            while x < map.width {
                let index = y * map.width + x;
                if !matches!(map.tiles[index], TileType::Wall) {
                    x += 1;
                    continue;
                }

                let mut sprite = wall_sprite(index);
                let mut length = 1;
                // Only exposed walls need collision, and each of those stays a single tile
                let exposed = touches_open_space(map, x, y);

                // Hidden walls never collide, so a row of matching ones is drawn as one sprite.
                // This cuts the number of objects Bevy has to process every frame.
                if !exposed {
                    while length < MAX_STRIP && x + length < map.width {
                        let next = index + length;
                        if !matches!(map.tiles[next], TileType::Wall)
                            || touches_open_space(map, x + length, y)
                            || (is_level_two && minerals[next] != minerals[index])
                        {
                            break;
                        }
                        length += 1;
                    }
                    sprite.custom_size = Some(Vec2::new(length as f32 * TILE_SIZE, TILE_SIZE));
                    sprite.image_mode = SpriteImageMode::Tiled {
                        tile_x: true,
                        tile_y: true,
                        // the art is 16px and a tile is 32 units
                        stretch_value: 2.,
                    };
                }

                let translation = Vec3::new(
                    (x as f32 + length as f32 / 2.) * TILE_SIZE,
                    (y as f32 + 0.5) * TILE_SIZE,
                    1.,
                );
                let mut tile = commands.spawn((sprite, Transform::from_translation(translation)));
                if exposed {
                    tile.insert(Brick);
                } else {
                    tile.insert(BuriedTile);
                }
                x += length;
            }
        }

        return;
    }
    let mut y_offset = 0.;
    while y_offset < LEVEL_H {
        let mut x_offset = 0.;
        while x_offset < LEVEL_LEN {
            commands.spawn((
                Sprite::from_image(background_image.0.clone()),
                Transform::from_xyz(x_offset, y_offset, 0.),
                Background,
            ));

            x_offset += WIN_W;
        }

        y_offset += WIN_H;
    }

    // Spawn floor
    let mut i = 0;
    let mut t = Vec3::new(
        -WIN_W / 2. + TILE_SIZE / 2.,
        -WIN_H / 2. + TILE_SIZE / 2.,
        1.,
    );
    while (i as f32) * TILE_SIZE < LEVEL_LEN {
        commands
            .spawn((
                Sprite {
                    image: brick_image.0.clone(),
                    custom_size: Some(Vec2::splat(TILE_SIZE)),
                    ..default()
                },
                Transform {
                    translation: t,
                    ..default()
                },
                Brick,
            ))
            .insert(Brick);

        i += 1;
        t += Vec3::new(TILE_SIZE, 0., 0.);
    }

    // Spawn some obstacle tiles

    // Tiles are 32 units in world/game space, despite being 16 pixel units in resolution

    // Left tower to player 2 blocks tall part 1
    t = Vec3::new(-160., (-WIN_H / 2.) + TILE_SIZE + 16., 1.);
    spawn_tile(&mut commands, &brick_image, t);
    t = Vec3::new(-160., (-WIN_H / 2.) + TILE_SIZE + 48., 1.);
    spawn_tile(&mut commands, &brick_image, t);
    // Left tower part 2
    t += Vec3::new(32., -32., 0.);
    spawn_tile(&mut commands, &brick_image, t);
    t += Vec3::new(0., 32., 0.);
    spawn_tile(&mut commands, &brick_image, t);

    // uh quick reset for t
    t = Vec3::new(48., (-WIN_H / 2.) + TILE_SIZE + 16., 1.);

    // Right tower 2 blocks tall part 1
    t += Vec3::new(256., 0., 0.);
    spawn_tile(&mut commands, &brick_image, t);
    t += Vec3::new(0., 32., 0.);
    spawn_tile(&mut commands, &brick_image, t);
    // Right tower part 2
    t += Vec3::new(32., -32., 0.);
    spawn_tile(&mut commands, &brick_image, t);
    t += Vec3::new(0., 32., 0.);
    spawn_tile(&mut commands, &brick_image, t);
    // Right tower part 3
    t += Vec3::new(32., -32., 0.);
    spawn_tile(&mut commands, &brick_image, t);
    t += Vec3::new(0., 32., 0.);
    spawn_tile(&mut commands, &brick_image, t);
}

// The open tile nearest the middle of the room that stands on the room's floor.
// Columns over a shaft or hole are skipped so lamps never hang in mid air.
fn lamp_position(map: &RoomMap, room: &Room) -> Option<Vec2> {
    let wall = |x: usize, y: usize| matches!(map.tiles[y * map.width + x], TileType::Wall);
    let center = (room.x + room.width / 2.) as usize;
    let floor = room.y as usize;
    let top = (room.y + room.height) as usize;

    (0..room.width as usize / 2)
        .flat_map(|offset| [center - offset, center + offset])
        .find_map(|x| {
            if !wall(x, floor - 1) {
                return None;
            }
            // Terrain hills can raise the floor, so climb until the tile is open
            let y = (floor..top).find(|&y| !wall(x, y))?;
            Some(Vec2::new(
                (x as f32 + 0.5) * TILE_SIZE,
                (y as f32 + 0.5) * TILE_SIZE,
            ))
        })
}

// True if any of the 8 tiles around (x, y) is open. 
pub fn touches_open_space(map: &RoomMap, x: usize, y: usize) -> bool {
    (-1..=1).any(|dy: i32| {
        (-1..=1).any(|dx: i32| {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            nx >= 0
                && ny >= 0
                && (nx as usize) < map.width
                && (ny as usize) < map.height
                && matches!(map.tiles[ny as usize * map.width + nx as usize], TileType::Empty)
        })
    })
}

// Adapted from CS1666_examples
pub fn spawn_tile(commands: &mut Commands, brick_image: &Res<BrickImage>, translation: Vec3) {
    commands
        .spawn((
            Sprite {
                image: brick_image.0.clone(),
                custom_size: Some(Vec2::splat(TILE_SIZE)),
                ..default()
            },
            Transform {
                translation: translation,
                ..default()
            },
            Brick,
        ))
        .insert(Brick);
}

impl Default for ActiveLevel {
    fn default() -> Self {
        Self {
            map: None,
            spawn: Vec2::new(0., LEVEL_BOTTOM + TILE_SIZE + PLAYER_SIZE.y / 2.),
            bounds_min: Vec2::new(LEVEL_LEFT, LEVEL_BOTTOM),
            bounds_max: Vec2::new(LEVEL_RIGHT, LEVEL_TOP),
            enemies: EnemySpawns::default(),
            lamps: vec![Vec2::new(4. * TILE_SIZE, LEVEL_BOTTOM + TILE_SIZE + 16.)],
            orbs: Vec::new(),
        }
    }
}

impl ActiveLevel {
    pub fn procedural(settings: DungeonSpecs) -> Self {
        let DungeonLayout {
            mut map,
            vert_hallways,
            horz_hallways,
            side_rooms,
            ..
        } = generate_dungeon(settings);

        // Choose the room nearest the map's upper-left corner.
        let (start_room, room) = map
            .rooms
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let a_distance = a.x.powi(2) + (map.height as f64 - a.y - a.height).powi(2);

                let b_distance = b.x.powi(2) + (map.height as f64 - b.y - b.height).powi(2);

                a_distance.total_cmp(&b_distance)
            })
            .expect("Dungeon generation produced no rooms");

        let spawn_x = room.x as usize + 3;
        let floor_y = room.y as usize;

        // Reserve a small landing pad with room for the 40×64 player.
        for x in spawn_x - 1..=spawn_x + 1 {
            map.tiles[(floor_y - 1) * map.width + x] = TileType::Wall;

            for y in floor_y..floor_y + 3 {
                map.tiles[y * map.width + x] = TileType::Empty;
            }
        }

        let bounds_max = Vec2::new(map.width as f32 * TILE_SIZE, map.height as f32 * TILE_SIZE);

        // After the landing pad so enemies see the final tiles; the start room stays empty
        let enemies = place_enemies(
            &map, 
            &horz_hallways, &vert_hallways, 
            Some(start_room), settings.seed,
        );
        info!(
            "Placed {} flytraps and {} geralds",
            enemies.flytraps.len(),
            enemies.geralds.len()
        );
        let lamps: Vec<Vec2> = map
            .rooms
            .iter()
            .filter_map(|room| lamp_position(&map, room))
            .collect();
        let orbs = place_orbs(&map, &side_rooms, Some(start_room), settings.seed)
            .into_iter()
            .map(|t| Vec2::new((t.x as f32 + 0.5) * TILE_SIZE, (t.y as f32 + 1.) * TILE_SIZE))
            .collect();
        Self {
            spawn: Vec2::new(
                (spawn_x as f32 + 0.5) * TILE_SIZE,
                floor_y as f32 * TILE_SIZE + PLAYER_SIZE.y / 2.,
            ),
            bounds_min: Vec2::ZERO,
            bounds_max,
            map: Some(map),
            enemies,
            lamps,
            orbs,
        }
    }
}

impl ActiveLevel {
    // Level 2 only: put hives in a few rooms 
    pub fn add_hives(&mut self, seed: u64) {
        let Some(map) = &self.map else {
            return;
        };
        let spawn = (self.spawn / TILE_SIZE).floor();
        let start_room = map.rooms.iter().position(|r| {
            let (x, y) = (spawn.x as f64, spawn.y as f64);
            x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
        });
        self.enemies.place_hives(map, start_room, seed);
    }
}

pub fn intro_only(active: Res<ActiveLevel>) -> bool {
    active.map.is_none()
}