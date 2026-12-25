use bevy::{
    prelude::*,
    ui_widgets::{Activate, Button},
};

use crate::{GameState, intro::PixelFont, loading::despawn_with};

// Dying this many times in one run ends it
pub const MAX_DEATHS: u32 = 3;

// Deaths in the current run, counted across all levels
#[derive(Resource, Default)]
pub struct Deaths(pub u32);

#[derive(Component)]
struct GameOverScreen;

pub struct GameOverPlugin;
impl Plugin for GameOverPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Deaths>()
            // A new run starts from the title screen or from Play Again on the win screen
            .add_systems(OnEnter(GameState::Title), reset_deaths)
            .add_systems(OnEnter(GameState::Win), reset_deaths)
            .add_systems(OnEnter(GameState::GameOver), spawn_game_over)
            .add_systems(OnExit(GameState::GameOver), despawn_with::<GameOverScreen>);
    }
}

fn reset_deaths(mut deaths: ResMut<Deaths>) {
    deaths.0 = 0;
}

fn spawn_game_over(mut commands: Commands, font: Res<PixelFont>) {
    let text_font = |size: f32| TextFont {
        font: font.0.clone().into(),
        font_size: FontSize::Px(size),
        ..default()
    };

    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(64),
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(100),
            GameOverScreen,
        ))
        .with_children(|screen| {
            screen.spawn((
                Text::new("Game over"),
                text_font(64.),
                TextColor(Color::srgb(0.85, 0.15, 0.15)),
            ));
            // A button, so someone still mashing jump doesn't skip this screen
            screen
                .spawn((
                    Button,
                    Node {
                        padding: UiRect::axes(px(28), px(18)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(1., 0.82, 0.25)),
                ))
                .with_children(|button| {
                    button.spawn((
                        Text::new("Restart"),
                        text_font(20.),
                        TextColor(Color::BLACK),
                    ));
                })
                .observe(|_: On<Activate>, mut next_state: ResMut<NextState<GameState>>| {
                    next_state.set(GameState::Title);
                });
        });
}