use bevy::prelude::*;

use crate::{GameState, intro::PixelFont, loading::despawn_with};

// Shown after the boss dies, one screen per entry
const ENDING: [&str; 5] = [
    "The thing at the bottom is finally still.",
    "Behind it lies more salvage than the Company could count in a lifetime.",
    "And past that, a narrow shaft, leading up.",
    "You fill your pack.",
    "Salvage pays by the pound.",
];
const CHARS_PER_SECOND: f32 = 24.;

#[derive(Component)]
struct EndingScreen;

#[derive(Component)]
struct EndingText;

#[derive(Resource, Default)]
struct Page {
    index: usize,
    typed: f32,
}

pub struct EndingPlugin;
impl Plugin for EndingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Page>()
            .add_systems(OnEnter(GameState::Ending), spawn_ending)
            .add_systems(Update, type_ending.run_if(in_state(GameState::Ending)))
            .add_systems(OnExit(GameState::Ending), despawn_with::<EndingScreen>);
    }
}

fn spawn_ending(mut commands: Commands, font: Res<PixelFont>, mut page: ResMut<Page>) {
    *page = Page::default();
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(100),
            EndingScreen,
        ))
        .with_children(|screen| {
            screen
                .spawn(Node {
                    width: px(900),
                    height: px(200),
                    ..default()
                })
                .with_children(|area| {
                    area.spawn((
                        Text::new(""),
                        TextFont {
                            font: font.0.clone().into(),
                            font_size: FontSize::Px(24.),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                        EndingText,
                    ));
                });
        });
}

fn type_ending(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut page: ResMut<Page>,
    mut text: Single<&mut Text, With<EndingText>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next_state.set(GameState::Win);
        return;
    }

    let length = ENDING[page.index].chars().count() as f32;
    if keys.just_pressed(KeyCode::Space) {
        if page.typed < length {
            page.typed = length;
        } else if page.index + 1 < ENDING.len() {
            page.index += 1;
            page.typed = 0.;
        } else {
            next_state.set(GameState::Win);
            return;
        }
    } else {
        page.typed += CHARS_PER_SECOND * time.delta_secs();
    }

    text.0 = ENDING[page.index].chars().take(page.typed as usize).collect();
}