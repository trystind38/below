use bevy::prelude::*;

use crate::{
    GameState,
    intro::{PixelFont, TypeSound, play_type_sound},
    loading::despawn_with,
};

// Shown after the boss dies, one screen per entry
const ENDING: [&str; 5] = [
    "The thing at the bottom is finally still.",
    "Behind it lies more salvage than the Company could count in a lifetime.",
    "And past that, a narrow shaft, leading up.",
    "You fill your pack.",
    "Salvage pays by the pound.",
];
const CHARS_PER_SECOND: f32 = 24.;

const TEAM_NAME: &str = "Knights of the Round Table";
const TEAM: [&str; 7] = [
    "Jake Biondolillo",
    "Finn Snyder",
    "Aiden McCoy",
    "Caleb Sarmiento",
    "Nicholas Myers",
    "Nick Cheddar",
    "Trystin DeRemer",
];
const FONT_CREDIT: &str = "Font: Press Start 2P by CodeMan38 (SIL OFL)";

#[derive(Component)]
struct EndingScreen;

#[derive(Component)]
struct EndingText;

#[derive(Component)]
struct CreditsScreen;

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
            .add_systems(OnExit(GameState::Ending), despawn_with::<EndingScreen>)
            .add_systems(OnEnter(GameState::Credits), spawn_credits)
            .add_systems(Update, leave_credits.run_if(in_state(GameState::Credits)))
            .add_systems(OnExit(GameState::Credits), despawn_with::<CreditsScreen>);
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
    mut commands: Commands,
    sound: Res<TypeSound>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next_state.set(GameState::Credits);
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
            next_state.set(GameState::Credits);
            return;
        }
    } else {
        let before = page.typed as usize;
        page.typed += CHARS_PER_SECOND * time.delta_secs();
        play_type_sound(&mut commands, &sound, ENDING[page.index], before, page.typed as usize);
    }

    text.0 = ENDING[page.index].chars().take(page.typed as usize).collect();
}

fn spawn_credits(mut commands: Commands, font: Res<PixelFont>) {
    let line = |words: &str, size: f32, color: Color| {
        (
            Text::new(words),
            TextFont {
                font: font.0.clone().into(),
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(color),
        )
    };
    let gold = Color::srgb(1., 0.82, 0.25);
    let gray = Color::srgb(0.55, 0.55, 0.55);

    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(22),
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(100),
            CreditsScreen,
        ))
        .with_children(|screen| {
            screen.spawn(line("Below", 48., gold));
            screen.spawn(line(TEAM_NAME, 20., gold));
            for name in TEAM {
                screen.spawn(line(name, 20., Color::WHITE));
            }
            screen.spawn(line(FONT_CREDIT, 12., gray));
            screen.spawn(line("Press space to continue", 14., gray));
        });
}

fn leave_credits(keys: Res<ButtonInput<KeyCode>>, mut next_state: ResMut<NextState<GameState>>) {
    if keys.just_pressed(KeyCode::Space) {
        next_state.set(GameState::Win);
    }
}