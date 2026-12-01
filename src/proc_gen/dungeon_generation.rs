use crate::proc_gen::terrain_features::decorate_map;
use crate::proc_gen::{
    geometry::{Edge, Point},
    hallway_gen::{HorzHallway, VertHallway, carve_hallways},
    mst::minimum_spanning_tree,
    platform_gen::{Platform, generate_platforms},
    room_generation::{DungeonSpecs, Room, RoomMap, TileType, map_rooms},
    triangulation_generation::triangulate,
};
use rand::{Rng, SeedableRng, rngs::StdRng};
use rand::seq::SliceRandom;

pub struct DungeonLayout {
    pub map: RoomMap,
    pub side_rooms: Vec<Room>,
    pub points: Vec<Point>,
    pub delauney_edges: Vec<Edge>,
    pub mst_edges: Vec<Edge>,
    pub selected_edges: Vec<Edge>,
    pub vert_hallways: Vec<VertHallway>,
    pub horz_hallways: Vec<HorzHallway>,
    pub platforms: Vec<Platform>,
}

pub fn generate_dungeon(settings: DungeonSpecs) -> DungeonLayout {
    let seed = settings.seed;
    let mut map = map_rooms(settings);

    // Get the center all rooms
    let points: Vec<Point> = map
        .rooms
        .iter()
        .map(|room| {
            let (cx, cy) = room.center();
            Point { x: cx, y: cy }
        })
        .collect();

    // Delaunay triangulation
    let delauney_edges = triangulate(&points);
    // MST from Delaunay edges
    let mst_edges = minimum_spanning_tree(&points, &delauney_edges);

    // Select edges for hallways
    let mut selected_edges = mst_edges.clone();

    // Seeded so the same seed always gives the same loops
    let mut rng = StdRng::seed_from_u64(seed);
    for edge in &delauney_edges {
        let in_mst = mst_edges.iter().any(|e| e.a == edge.a && e.b == edge.b);
        if !in_mst && rng.gen_bool(0.2) {
            selected_edges.push(*edge);
        }
    }

    // Carve hallways
    let (vert_hallways, horz_hallways) = carve_hallways(&mut map, &selected_edges);

    // Generate vertical platforms
    let platforms = generate_platforms(&mut map, &vert_hallways, seed);

    // Add terrain features to every room and horizontal hallway
    decorate_map(&mut map, seed);

    const SIDE_ROOM_TARGET: usize = 20;

    let mut entrances_by_room = find_side_room_entrances(&map);
    entrances_by_room.shuffle(&mut rng);

    for entrances in &mut entrances_by_room {
        entrances.shuffle(&mut rng);
    }

    let mut side_rooms = Vec::new();

    // First pass gives each room a chance at one side room
    // Second pass tries rooms that already got one
    for _ in 0..2 {
        for entrances in &mut entrances_by_room {
            if side_rooms.len() == SIDE_ROOM_TARGET {
                break;
            }

            while let Some((x, y, direction)) = entrances.pop() {

                let room = try_side_room(&mut map, x, y, direction, &mut rng);

                if let Some(room) = room {
                    side_rooms.push(room);
                    break;
                }
            }
        }
    }

    let rooms_from_main_rooms = side_rooms.len();

    if side_rooms.len() < SIDE_ROOM_TARGET {
        let mut ledges: Vec<_> = platforms.iter().collect();
        ledges.shuffle(&mut rng);

        for ledge in ledges {
            if side_rooms.len() == SIDE_ROOM_TARGET {
                break;
            }

            let floor_y = ledge.y + 1;
            let left = ledge.x;
            let right = ledge.x + ledge.width - 1;

            // Each pair is the edge tile of the ledge and the direction to carve.
            for (edge_x, direction) in [(left, -1), (right, 1)] {
                let entrance_x = edge_x + direction;

                if !platform_entry_clear(&map, edge_x, floor_y, direction) {
                    continue;
                }

                if let Some(room) = try_side_room(&mut map, entrance_x, floor_y, direction, &mut rng) {
                    side_rooms.push(room);
                    break;
                }
            }
        }
    }

    bevy::log::debug!("Placed {} of 20 side rooms", side_rooms.len());

    DungeonLayout {
        map,
        side_rooms,
        points,
        delauney_edges,
        mst_edges,
        selected_edges,
        vert_hallways,
        horz_hallways,
        platforms,
    }
}

// Each entrance is (x, y, direction)
// x and y are the first hallway tile outside the room
// Direction is -1 for left wall, 1 for right wall
fn find_side_room_entrances(map: &RoomMap) -> Vec<Vec<(i32, i32, i32)>> {
    let mut entrances = Vec::new();

    let is_wall = |x: i32, y: i32| {
        matches!(map.tiles[y as usize * map.width + x as usize], TileType::Wall)
    };

    for room in &map.rooms {
        let mut room_entrances = Vec::new();
        let left = room.x as i32;
        let right = (room.x + room.width) as i32 - 1;
        let bottom = room.y as i32;
        let top = (room.y + room.height) as i32;

        for (wall_x, direction) in [(left, -1), (right, 1)] {
            let outside_x = wall_x + direction;
            let inside_x = wall_x - direction;

            // Leave the outer border intact.
            if outside_x <= 0 || outside_x >= map.width as i32 - 1 {
                continue;
            }

            // Allow a floor raised by up to three tiles of terrain.
            for y in bottom..=bottom + 3 {
                if y + 4 > top {
                    break;
                }

                // Check two columns because the player is wider than one tile.
                let has_floor = is_wall(wall_x, y - 1) && is_wall(inside_x, y - 1);
                let approach_is_clear = (y..y + 4)
                    .all(|row| !is_wall(wall_x, row) && !is_wall(inside_x, row));
                let wall_is_closed = (y..y + 4).all(|row| is_wall(outside_x, row));

                if has_floor && approach_is_clear && wall_is_closed {
                    room_entrances.push((outside_x, y, direction));
                    break;
                }
            }
        }
        entrances.push(room_entrances);
    }

    entrances
}

fn try_side_room(
    map: &mut RoomMap,
    x: i32,
    floor_y: i32,
    direction: i32,
    rng: &mut StdRng,
) -> Option<Room> {
    let mut lengths = [3, 4, 5, 6];
    lengths.shuffle(rng);

    for length in lengths {
        if let Some(room) = carve_side_room(map, x, floor_y, direction, length) {
            return Some(room);
        }
    }

    None
}

fn carve_side_room(
    map: &mut RoomMap,
    entrance_x: i32,
    floor_y: i32,
    direction: i32,
    hallway_length: i32,
) -> Option<Room> {
    const ROOM_WIDTH: i32 = 9;
    const ROOM_HEIGHT: i32 = 6;
    const HALLWAY_HEIGHT: i32 = 4;

    let total_length = hallway_length + ROOM_WIDTH;

    // Check the hallway, room, and one tile of surrounding rock.
    // The entrance side stays open to the main room.
    for distance in 0..=total_length {
        let x = entrance_x + distance * direction;

        // Start checking the taller ceiling one column before the small room.
        let height = if distance >= hallway_length - 1 {
            ROOM_HEIGHT
        } else {
            HALLWAY_HEIGHT
        };

        if x <= 0 || x >= map.width as i32 - 1 {
            return None;
        }
        if floor_y < 1 || floor_y + height >= map.height as i32 {
            return None;
        }

        for y in floor_y - 1..=floor_y + height {
            let index = y as usize * map.width + x as usize;

            if !matches!(map.tiles[index], TileType::Wall) {
                return None;
            }
        }
    }

    // The whole space fits. Carve only the interior.
    for distance in 0..total_length {
        let x = entrance_x + distance * direction;
        let height = if distance < hallway_length {
            HALLWAY_HEIGHT
        } else {
            ROOM_HEIGHT
        };

        for y in floor_y..floor_y + height {
            let index = y as usize * map.width + x as usize;
            map.tiles[index] = TileType::Empty;
        }
    }

    let first_room_x = entrance_x + hallway_length * direction;
    let last_room_x = entrance_x + (total_length - 1) * direction;

    Some(Room::new(
        first_room_x.min(last_room_x) as f64,
        floor_y as f64,
        ROOM_WIDTH as f64,
        ROOM_HEIGHT as f64,
    ))
}

fn platform_entry_clear(
    map: &RoomMap,
    edge_x: i32,
    floor_y: i32,
    direction: i32,
) -> bool {
    let entrance_x = edge_x + direction;
    let inside_x = edge_x - direction;

    if entrance_x <= 0 || entrance_x >= map.width as i32 - 1 {
        return false;
    }
    if floor_y + 3 >= map.height as i32 {
        return false;
    }

    for y in floor_y..floor_y + 4 {
        let row = y as usize * map.width;

        // The two tiles over the ledge give the player room to stand.
        if !matches!(map.tiles[row + edge_x as usize], TileType::Empty)
            || !matches!(map.tiles[row + inside_x as usize], TileType::Empty)
        {
            return false;
        }

        // Only open a doorway on the end that touches a solid shaft wall.
        if !matches!(map.tiles[row + entrance_x as usize], TileType::Wall) {
            return false;
        }
    }

    true
}