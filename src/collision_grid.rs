use std::collections::HashMap;

use bevy::prelude::*;

use crate::{
    GameState, TILE_SIZE,
    level::{Brick, setup_level},
};

// Every collidable Brick, bucketed by tile, so collision checks only look at the bricks near them
#[derive(Resource, Default)]
pub struct CollisionGrid {
    cells: HashMap<IVec2, Vec<Vec2>>,
    rows: (i32, i32),
}

pub struct CollisionGridPlugin;
impl Plugin for CollisionGridPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CollisionGrid>()
            .add_systems(OnEnter(GameState::Playing), rebuild.after(setup_level))
            .add_systems(PreUpdate, rebuild);
    }
}

fn cell_of(pos: Vec2) -> IVec2 {
    (pos / TILE_SIZE).floor().as_ivec2()
}

fn rebuild(
    mut grid: ResMut<CollisionGrid>,
    bricks: Query<&Transform, With<Brick>>,
    added: Query<(), Added<Brick>>,
    mut removed: RemovedComponents<Brick>,
) {
    let removed_any = removed.read().count() > 0;
    if added.is_empty() && !removed_any {
        return;
    }

    grid.cells.clear();
    let mut rows = (i32::MAX, i32::MIN);
    for tf in &bricks {
        let pos = tf.translation.truncate();
        let cell = cell_of(pos);
        rows = (rows.0.min(cell.y), rows.1.max(cell.y));
        grid.cells.entry(cell).or_default().push(pos);
    }
    grid.rows = if grid.cells.is_empty() { (0, -1) } else { rows };
}

impl CollisionGrid {
    // Brick centers in the cells covering min..max
    fn in_cells(&self, min: Vec2, max: Vec2) -> impl Iterator<Item = Vec2> + '_ {
        let (lo, hi) = (cell_of(min), cell_of(max));
        (lo.y..=hi.y)
            .flat_map(move |y| (lo.x..=hi.x).map(move |x| IVec2::new(x, y)))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .copied()
    }

    // Bricks that could touch a box of `size` at `pos`, with slack for anything pushed up to ~40px
    pub fn near(&self, pos: Vec2, size: Vec2) -> impl Iterator<Item = Vec2> + '_ {
        let reach = size / 2. + Vec2::splat(TILE_SIZE * 2.);
        self.in_cells(pos - reach, pos + reach)
    }

    // Bricks with centers between x_min and x_max, from y_min up to y_max
    pub fn column(&self, x_min: f32, x_max: f32, y_min: f32, y_max: f32) -> impl Iterator<Item = Vec2> + '_ {
        let y_min = y_min.max(self.rows.0 as f32 * TILE_SIZE);
        let y_max = y_max.min((self.rows.1 + 1) as f32 * TILE_SIZE);
        self.in_cells(Vec2::new(x_min, y_min), Vec2::new(x_max, y_max))
    }

    // Top of the highest brick whose top is at or below `y` and whose center is within `reach` of `x`
    pub fn ground_below(&self, x: f32, reach: f32, y: f32) -> Option<f32> {
        let (lo, hi) = (cell_of(Vec2::new(x - reach, y)).x, cell_of(Vec2::new(x + reach, y)).x);
        let start = cell_of(Vec2::new(x, y - TILE_SIZE / 2.)).y.min(self.rows.1);

        // Rows hold disjoint bands of centers, so the first row with a match has the highest top
        for row in (self.rows.0..=start).rev() {
            let top = (lo..=hi)
                .filter_map(|cx| self.cells.get(&IVec2::new(cx, row)))
                .flatten()
                .filter(|b| (b.x - x).abs() < reach && b.y + TILE_SIZE / 2. <= y)
                .map(|b| b.y + TILE_SIZE / 2.)
                .max_by(f32::total_cmp);
            if top.is_some() {
                return top;
            }
        }
        None
    }
}
