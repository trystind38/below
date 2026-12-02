use bevy::prelude::*;

use crate::{
    GameState, TILE_SIZE,
    combat::overlaps,
    level::ActiveLevel,
    loading::{LoadingAssets, despawn_with},
    player::{PLAYER_SIZE, Player},
    stats::{Health, Hitbox},
};

const LAMP_HITBOX_SIZE: Vec2 = Vec2::new(TILE_SIZE, TILE_SIZE);
const LAMP_ART_SIZE: Vec2 = Vec2::new(TILE_SIZE, TILE_SIZE * 3.);

#[derive(Component)]
pub struct Lamp{
    available: bool,
}

#[derive(Resource)]
struct LampImage(Handle<Image>);

pub struct LampPlugin;
impl Plugin for LampPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_lamp)
            .add_systems(OnEnter(GameState::Playing), spawn_lamps)
            .add_systems(Update, touch_lamp.run_if(in_state(GameState::Playing)))
            .add_systems(OnExit(GameState::Playing), despawn_with::<Lamp>);
    }
}

fn load_lamp(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut loading_assets: ResMut<LoadingAssets>,
) {
    let image: Handle<Image> = asset_server.load("UI/Lamppost.png");
    loading_assets.0.push(image.clone().untyped());
    commands.insert_resource(LampImage(image));
}

fn spawn_lamp_at(commands: &mut Commands, image: &LampImage, pos: Vec2) {
    // Align the bottom of the artwork with the bottom of the checkpoint tile.
    let art_offset_y = (LAMP_ART_SIZE.y - LAMP_HITBOX_SIZE.y) / 2.;

    commands
        .spawn((
            Lamp { available: true },
            Hitbox(LAMP_HITBOX_SIZE),
            Transform::from_translation(pos.extend(1.)),
            Visibility::default(),
        ))
        .with_children(|parent| {
            parent.spawn((
                Sprite {
                    image: image.0.clone(),
                    custom_size: Some(LAMP_ART_SIZE),
                    ..default()
                },
                Transform::from_xyz(0., art_offset_y, 0.),
            ));
        });
}

fn touch_lamp(
    player: Single<(&Transform, &mut Player, &mut Health, &Hitbox)>,
    mut lamps: Query<(&Transform, &Hitbox, &mut Lamp)>,
) {
    let (player_tf, mut player, mut health, player_box) = player.into_inner();
    let player_pos = player_tf.translation.truncate();

    for (lamp_tf, lamp_box, mut lamp) in &mut lamps {
        let lamp_pos = lamp_tf.translation.truncate();
        if overlaps(player_pos, player_box.0, lamp_pos, lamp_box.0) {
            if lamp.available {
                health.current = (health.current + 20.).min(health.max);
                lamp.available = false;
            }
            player.last_checkpoint = lamp_pos;
            
        }
    }
}

fn spawn_lamps(
    mut commands: Commands, 
    sheet: Res<LampImage>,
    active: Res<ActiveLevel>) 
{
    for &pos in &active.lamps {
        spawn_lamp_at(&mut commands, &sheet, pos);
    }
}