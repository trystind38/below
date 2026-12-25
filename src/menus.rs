use bevy::prelude::*;

use crate::{GameState, hud::RunTime, loading::despawn_with};

#[derive(Component)]
struct MenuUi;

// The level select, Back buttons and slideshow were removed.
// The title screen, intro and Play Again button live in intro.rs.
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Win), setup_win_screen)
            .add_systems(OnExit(GameState::Win), despawn_with::<MenuUi>);
    }
}

fn setup_win_screen(mut commands: Commands, run: Res<RunTime>) {
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(24),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.07, 0.09, 0.12)),
            MenuUi,
        ))
        .with_children(|screen| {
            screen.spawn((
                Text::new("You win!"),
                TextFont {
                    font_size: FontSize::Px(36.0),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
            screen.spawn((
                Text::new(format!("Clear time {}", run.formatted())),
                TextFont {
                    font_size: FontSize::Px(24.0),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
        });
}