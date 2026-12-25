use bevy::prelude::*;

use crate::{
    GameState,
    burst_meter::{BurstMeter, FORCEFIELD_METER_COST, enough_health},
    forcefield::ForceField,
    game_over::{Deaths, MAX_DEATHS},
    intro::PixelFont,
    level_progress::{CurrentLevel, LevelId},
    loading::despawn_with,
    player::Player,
    shining_road::ShiningRoad,
    stats::Health,
};

// Keep in sync with ROAD_METER_COST in shining_road.rs
const ROAD_METER_COST: f32 = 0.9;
const CARD_TIME: f32 = 2.5; // seconds a level name stays up

const GOLD: Color = Color::srgb(1., 0.82, 0.25);
const DIM: Color = Color::srgb(0.4, 0.4, 0.45);

// Time played in the current run, in seconds
#[derive(Resource, Default)]
pub struct RunTime(pub f32);

impl RunTime {
    pub fn formatted(&self) -> String {
        let seconds = self.0 as u32;
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

#[derive(Component)]
struct Hud;

#[derive(Component)]
struct LivesText;

#[derive(Component, Clone, Copy)]
enum Power {
    Road,
    Burst,
    Field,
}

#[derive(Component)]
struct LevelCard(Timer);

pub struct HudPlugin;
impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RunTime>()
            // A new run starts from the title screen or from Play Again on the win screen
            .add_systems(OnEnter(GameState::Title), reset_time)
            .add_systems(OnExit(GameState::Win), reset_time)
            .add_systems(OnEnter(GameState::Playing), (spawn_hud, spawn_level_card))
            .add_systems(
                Update,
                (count_time, update_lives, update_powers, fade_level_card)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(OnExit(GameState::Playing), despawn_with::<Hud>);
    }
}

fn reset_time(mut run: ResMut<RunTime>) {
    run.0 = 0.;
}

// Game time stops while paused, so the timer does too
fn count_time(time: Res<Time>, mut run: ResMut<RunTime>) {
    run.0 += time.delta_secs();
}

fn text(font: &PixelFont, words: &str, size: f32, color: Color) -> (Text, TextFont, TextColor) {
    (
        Text::new(words),
        TextFont {
            font: font.0.clone().into(),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

// Sits under the health bar and gold meter, top right
fn spawn_hud(mut commands: Commands, font: Res<PixelFont>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(20),
                top: px(64),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: px(10),
                ..default()
            },
            Hud,
        ))
        .with_children(|hud| {
            hud.spawn(Node {
                column_gap: px(16),
                ..default()
            })
            .with_children(|row| {
                for (power, label) in [(Power::Road, "Q"), (Power::Burst, "W"), (Power::Field, "E")] {
                    row.spawn((text(&font, label, 16., DIM), power));
                }
            });
            hud.spawn((text(&font, "", 14., Color::WHITE), LivesText));
        });
}

fn update_lives(deaths: Res<Deaths>, mut texts: Query<&mut Text, With<LivesText>>) {
    let left = MAX_DEATHS.saturating_sub(deaths.0);
    for mut text in &mut texts {
        text.0 = format!("Lives {left}");
    }
}

// Each letter lights up gold when its power can be used right now
fn update_powers(
    meter: Res<BurstMeter>,
    player: Single<(&Health, Has<ShiningRoad>, Has<ForceField>), With<Player>>,
    mut icons: Query<(&Power, &mut TextColor)>,
) {
    let (health, road_on, field_on) = player.into_inner();
    for (power, mut color) in &mut icons {
        let ready = match power {
            Power::Road => !road_on && meter.0 >= ROAD_METER_COST,
            Power::Burst => meter.is_full() && enough_health(health),
            Power::Field => !field_on && meter.0 >= FORCEFIELD_METER_COST,
        };
        color.0 = if ready { GOLD } else { DIM };
    }
}

fn spawn_level_card(mut commands: Commands, current: Res<CurrentLevel>, font: Res<PixelFont>) {
    let name = match current.0 {
        LevelId::Demo => return,
        LevelId::One => "Level 1",
        LevelId::Two => "Level 2",
        LevelId::Boss => "The Bottom",
    };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                top: percent(28),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Hud,
        ))
        .with_children(|row| {
            row.spawn((
                text(&font, name, 40., GOLD),
                LevelCard(Timer::from_seconds(CARD_TIME, TimerMode::Once)),
            ));
        });
}

fn fade_level_card(
    mut commands: Commands,
    time: Res<Time>,
    mut cards: Query<(Entity, &mut LevelCard, &mut TextColor)>,
) {
    for (entity, mut card, mut color) in &mut cards {
        card.0.tick(time.delta());
        // fades out over the last second
        color.0 = GOLD.with_alpha(card.0.remaining_secs().min(1.));
        if card.0.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}