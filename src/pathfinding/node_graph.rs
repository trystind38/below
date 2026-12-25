use std::collections::HashSet;

use bevy::{
    color::palettes::css::*,
    prelude::*,
};

use crate::{
    TILE_SIZE,
    level::ActiveLevel,
    pathfinding::astar::*,
    proc_gen::room_generation::{RoomMap, TileType},
};



#[derive(Component)]
pub struct NavNodeVisual;

impl NavNodeVisual {
    fn new(
        icon: Handle<Image>,
        t: (f32, f32, f32)
    ) -> (Sprite, Transform, NavNodeVisual) {(
        Sprite::from_image(icon),
        Transform {
            translation: Vec3::new(t.0, t.1, t.2),
            ..default()
        },
        NavNodeVisual,
    )}
}



pub fn grid_to_world(
    x: i32,
    y: i32,
    z: f32
) -> (f32, f32, f32) {(
    (x as f32 + 0.5) * TILE_SIZE,
    (y as f32 + 0.5) * TILE_SIZE,
    z as f32
)}

fn to_index(
    x: usize,
    y: usize,
    width: usize
) -> usize {
    (y * width) + x
}



// Visual Debug Helpers

fn visualize_nav_node(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    x: i32,
    y: i32,
) {
    let nav_icon_handle: Handle<Image> = asset_server.load("ui/misc_circle_smooth.png");
    commands.spawn(
        NavNodeVisual::new(
            nav_icon_handle.clone(),
            grid_to_world(x, y, 5.0)
        )
    );
}

fn draw_line(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    start: Vec2,
    end: Vec2,
    thickness: f32,
    color: Color,
) {
    // Find length, position, and angle to draw the line at
    let difference = end - start;
    let length = difference.length();
    let midpoint = (start + end) / 2.0;
    let angle = difference.y.atan2(difference.x);

    commands.spawn((
        Mesh2d(meshes.add(Rectangle::new(length, thickness))),
        MeshMaterial2d(materials.add(color)),
        Transform::from_translation(midpoint.extend(6.0)).with_rotation(Quat::from_rotation_z(angle)),
        NavNodeVisual,
    ));
}



fn is_walkable(
    map: &RoomMap,
    x: usize,
    y: usize
) -> bool {
    // Prevent any coordinates not even on the map
    if x >= map.width || y + 1 >= map.height {
        return false;
    }

    let current_tile = to_index(x, y, map.width);
    let above_tile = to_index(x, y + 1, map.width);

    matches!(
        map.tiles[current_tile], TileType::Wall)
        && matches!(map.tiles[above_tile], TileType::Empty
    )
}

pub fn find_walkable_tiles(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    active_level: &mut Res<ActiveLevel>,
) -> Vec<IVec2> {
    // Extract the RoomMap from the active_level resource
    let map: &RoomMap = match &active_level.map {
        Some(map) => map,
        None => &RoomMap { tiles: Vec::new(), rooms: Vec::new(), width: 0, height: 0 }
    };

    let mut walkable_tiles: Vec<IVec2> = Vec::new();
    for y in 0..map.height {
        for x in 0..map.width {
            if !is_walkable(map, x, y) { continue; }
            walkable_tiles.push(IVec2::new(x as i32,y as i32));
            // visualize_nav_node(commands, &asset_server, x as i32, y as i32);
        }
    }

    walkable_tiles
}

// Add neighbors to the main node_graph resource
pub fn identify_neighbors(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    node_graph: &mut ResMut<NodeGraph>,
    walkable_tiles: &Vec<IVec2>,
    active_level: &mut Res<ActiveLevel>,
) {
    // Extract the RoomMap from the active_level resource
    let map: &RoomMap = match &active_level.map {
        Some(map) => map,
        None => &RoomMap { tiles: Vec::new(), rooms: Vec::new(), width: 0, height: 0 }
    };



    // Same tiles as a set, so checking one doesn't mean searching the whole list
    let walkable: HashSet<IVec2> = walkable_tiles.iter().copied().collect();

    // Add every simple left or right neighbor on the same x plane
    for &current_node in walkable_tiles {
        // New set of neighbors for each node
        let mut neighbors: Vec<Neighbor> = Vec::new();



        // Horizontal Walkable Neighbors

        // Check on either side of the current_tile
        for direction in [-1,1] {
            // If there's a node left or right that is traversable
            let possible = current_node + IVec2::new(direction, 0);
            if walkable.contains(&possible) {
                neighbors.push( Neighbor {
                    position: possible,
                    traversal_cost: 1,
                    traversal_type: TraversalType::Walk,
                });

                // // Debug draw neighbor connection
                // let home = Vec2::new((current_node.x as f32 + 0.5) * TILE_SIZE, (current_node.y as f32 + 0.5) * TILE_SIZE);
                // let neighbor = Vec2::new((possible.x as f32 + 0.5) * TILE_SIZE , (possible.y as f32 + 0.5) * TILE_SIZE);
                // draw_line(commands, meshes, materials, home, neighbor, 5.0, Color::Srgba(SILVER));
            }
        }



        // Vertical Neighbors (falling and jumping)

        // How many tiles out will we assume can be fallen-to OR jumped-TO from any height
        // 1 is good for optimization reasons, any more is if you really care about falling the most efficient way
        let jump_range: i32 = 2;
        let fall_range: i32 = 2;

        // Stop falls from insane heights
        let max_fall_distance: i32 = 10;

        // Base jump heigh limit for the entire node graph generation
        // Specific enemies can limit this on their own by using a cost limit?
        let jump_height_limit: i32 = 5;

        // Check on either side
        for direction in [-1,1] {
            let mut x = current_node.x + direction;



            // Jump-to neighbors

            // messier than the Fall-to neighbors implementation

            for _ in 0..jump_range {
                let current_x = x;

                // Check the column at current_x
                // If at any elevation, there is a walkable tile, then connect that with a jump traversal type
                for y in (current_node.y + 1)..(current_node.y + jump_height_limit) {
                    let possible = IVec2::new(current_x, y as i32);

                    // Jumpable only if the spot and column where the jumping happens is the Empty TileType
                    let jump_column = to_index(current_node.x as usize, y as usize, map.width);

                    // Landing space is the spot next to the tile that would be landed on, according to what direction the jump is from (-1 or 1)
                    // kinda like where the enemy will shift over from a perfectly vertical jump
                    let landing_space = to_index((possible.x - direction) as usize, possible.y as usize, map.width);

                    // Some sort of edge case check
                    if !matches!(map.tiles[jump_column], TileType::Empty) {
                        break; // NO JUMP
                    }

                    if matches!(map.tiles[landing_space], TileType::Empty)
                        && matches!(map.tiles[landing_space + map.width], TileType::Empty) // Edge case to check for the block above the landing_space
                        && walkable.contains(&possible) {
                        // This means that there's a walkable tile, meaning a jump can be done to this node!
                        let cost = manhattan_distance(current_node, possible);

                        // Only if the node with the jump TraversalType isn't already there
                        if !neighbors.iter().any(|neighbor| neighbor.position == possible && neighbor.traversal_type == TraversalType::Jump) {
                            neighbors.push( Neighbor {
                                position: possible,
                                traversal_cost: cost,
                                traversal_type: TraversalType::Jump
                            });

                            // // Debug draw neighbor connection
                            // // add 1 to the position so there's room for parallel connections of the "Jump" traversal type
                            // let home = Vec2::new(((current_node.x as f32 + 0.5) * TILE_SIZE) - 4.0, (current_node.y as f32 + 0.5) * TILE_SIZE);
                            // let neighbor = Vec2::new(((possible.x as f32 + 0.5) * TILE_SIZE) - 4.0 , (possible.y as f32 + 0.5) * TILE_SIZE);
                            // draw_line(commands, meshes, materials, home, neighbor, 2.5, Color::Srgba(AQUA));
                        }
                    }
                }

                x += direction;
            }

            x = current_node.x + direction;



            // Fall-to neighbors
            for _ in 0..fall_range {
                let current_x = x;

                // Is the tile at current_node.x + current_x walkable? If so, you can't fall from here.
                if walkable.contains(&IVec2::new(current_x, current_node.y)) {
                    break;
                }

                // First check if x tiles out is blocked, meaning it's impossible to fall at the current x from y + 1 (above the tile and over 1)
                let fall_spot = to_index(x as usize, (current_node.y + 1) as usize, map.width);
                if !matches!(map.tiles[fall_spot], TileType::Empty) {
                    // Stop the fall check entirely to move on to either the next direction OR the next node as a whole (the outer outer for-loop)
                    break;
                }

                for y in ((current_node.y - max_fall_distance).clamp(0, map.height as i32)..current_node.y).rev() {
                    let possible = IVec2::new(current_x, y);

                    // There's a tile that can be fallen onto
                    if walkable.contains(&possible) {
                        // Fall cost can't be just 1 anymore..
                        // Should it be based on fall distance?
                        let cost = manhattan_distance(current_node, possible);

                        // Only if the node with the fall TraversalType isn't already there
                        if !neighbors.iter().any(|neighbor| neighbor.position == possible && neighbor.traversal_type == TraversalType::Fall) {
                            neighbors.push(Neighbor {
                                position: possible,
                                traversal_cost: cost,
                                traversal_type: TraversalType::Fall
                            });

                            // // Debug draw neighbor connection
                            // // add 1 to the position so there's room for parallel connections of the "Jump" traversal type
                            // let home = Vec2::new(((current_node.x as f32 + 0.5) * TILE_SIZE) + 4.0, (current_node.y as f32 + 0.5) * TILE_SIZE);
                            // let neighbor = Vec2::new(((possible.x as f32 + 0.5) * TILE_SIZE) + 4.0 , (possible.y as f32 + 0.5) * TILE_SIZE);
                            // draw_line(commands, meshes, materials, home, neighbor, 2.5, Color::Srgba(ORANGE));
                        }

                        // Stop the fall check here because once one is found, as there's definitely no more.
                        break;
                    }
                }

                x += direction;

            }
        }

        // Finished generating node graph
        node_graph.neighbors.insert(current_node, neighbors);
    }
}

// Main function
pub fn generate_node_graph(
    mut commands: Commands,
    mut node_graph: ResMut<NodeGraph>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    asset_server: Res<AssetServer>,
    mut active_level: Res<ActiveLevel>,
) {
    // Start by clearing the node graph resource
    node_graph.neighbors.clear();

    // Create a list of all walkable tiles
    let walkable_tiles: Vec<IVec2> = find_walkable_tiles(&mut commands, &asset_server, &mut active_level);

    // Populate the node_graph resource neighbors field
    // This completes the node graph generation
    identify_neighbors(&mut commands, &mut meshes, &mut materials, &mut node_graph, &walkable_tiles, &mut active_level);

    // // Test solving for a path with A*
    // let path = match astar_path(walkable_tiles[200], walkable_tiles[256], &node_graph) {
    //     Some(path) => path,
    //     None => vec![],
    // };

    // for node in &path {
    //     visualize_nav_node(&mut commands, &asset_server, node.x, node.y + 1);
    // }

    // println!("Path: {:#?}", path);
}