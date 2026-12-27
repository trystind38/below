use bevy::{
    prelude::*,
    ui_widgets::{Activate, Button},
};

use crate::{
    GameState,
    level::ActiveLevel,
    level_progress::{CurrentLevel, LevelId, start_level},
    loading::{LoadingAssets, despawn_with},
};

// The story, one screen per entry
const STORY: [&str; 6] = [
    "Salvage pays by the pound.",
    "You haul scrap out of the old depths and sell it to the Company. The deeper you go, the better it pays.",
    "Today, you went too far.",
    "The ground gave way, and the dark swallowed you whole.",
    "There is no climbing back. The only way out is down.",
    "So go. See what lies below.",
];
const CHARS_PER_SECOND: f32 = 28.;

const GOLD: Color = Color::srgb(1., 0.82, 0.25);
const GLOW: Color = Color::srgba(1., 0.7, 0.1, 0.07);
const GLOW_PULSE_SPEED: f32 = 2.;
const TITLE_SIZE: f32 = 96.;
const PROMPT_SIZE: f32 = 20.;
const STORY_SIZE: f32 = 24.;

#[derive(Resource)]
pub struct PixelFont(pub Handle<Font>);

#[derive(Resource)]
pub struct TypeSound(Handle<AudioSource>);

#[derive(Component)]
struct TitleScreen;

#[derive(Component)]
struct TitleGlow;

#[derive(Component)]
struct IntroScreen;

#[derive(Component)]
struct PlayAgain;

// The typed part of the story text
#[derive(Component)]
struct TypedText;

// The not-yet-typed part: invisible, so words don't jump to a new line mid-typing
#[derive(Component)]
struct HiddenText;

#[derive(Resource, Default)]
struct Typewriter {
    screen: usize,
    typed: f32, // characters shown so far
}

pub struct IntroPlugin;
impl Plugin for IntroPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Typewriter>()
            .add_systems(Startup, (load_font, load_type_sound))
            .add_systems(OnEnter(GameState::MainMenu), skip_level_select)
            .add_systems(OnEnter(GameState::Title), spawn_title)
            .add_systems(OnEnter(GameState::Intro), spawn_intro)
            .add_systems(OnEnter(GameState::Win), spawn_play_again)
            .add_systems(OnExit(GameState::Win), despawn_with::<PlayAgain>)
            .add_systems(
                Update,
                (
                    (start_on_space, pulse_glow).run_if(in_state(GameState::Title)),
                    run_intro.run_if(in_state(GameState::Intro)),
                ),
            )
            .add_systems(OnExit(GameState::Title), despawn_with::<TitleScreen>)
            .add_systems(OnExit(GameState::Intro), despawn_with::<IntroScreen>);
    }
}

fn load_font(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut loading_assets: ResMut<LoadingAssets>,
) {
    let font: Handle<Font> = asset_server.load("fonts/PressStart2P-Regular.ttf");
    loading_assets.0.push(font.clone().untyped());
    commands.insert_resource(PixelFont(font));
}

// The level select is no longer used: anything that leads there goes to the title screen
fn skip_level_select(mut next_state: ResMut<NextState<GameState>>) {
    next_state.set(GameState::Title);
}

fn text_font(font: &PixelFont, size: f32) -> TextFont {
    TextFont {
        font: font.0.clone().into(),
        font_size: FontSize::Px(size),
        ..default()
    }
}

// A black screen drawn over everything else
fn black_screen() -> (Node, BackgroundColor, GlobalZIndex) {
    (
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
    )
}

fn spawn_title(mut commands: Commands, font: Res<PixelFont>) {
    commands
        .spawn((black_screen(), TitleScreen))
        .with_children(|screen| {
            screen.spawn(Node::default()).with_children(|title| {
                // Faint copies spread around the word make it look lit up
                for radius in [3., 6., 10.] {
                    for i in 0..8 {
                        let offset = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * radius;
                        title.spawn((
                            Text::new("Below"),
                            text_font(&font, TITLE_SIZE),
                            TextColor(GLOW),
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(offset.x),
                                top: px(offset.y),
                                ..default()
                            },
                            TitleGlow,
                        ));
                    }
                }
                title.spawn((
                    Text::new("Below"),
                    text_font(&font, TITLE_SIZE),
                    TextColor(GOLD),
                    // positioned so it draws on top of the glow
                    Node {
                        position_type: PositionType::Relative,
                        ..default()
                    },
                    ZIndex(1),
                ));
            });
            screen.spawn((
                Text::new("Click space to start"),
                text_font(&font, PROMPT_SIZE),
                TextColor(Color::WHITE),
            ));
        });
}

fn pulse_glow(time: Res<Time>, mut glows: Query<&mut TextColor, With<TitleGlow>>) {
    let wave = 0.75 + 0.25 * (time.elapsed_secs() * GLOW_PULSE_SPEED).sin();
    for mut color in &mut glows {
        color.0 = GLOW.with_alpha(GLOW.alpha() * wave);
    }
}

fn start_on_space(keys: Res<ButtonInput<KeyCode>>, mut next_state: ResMut<NextState<GameState>>) {
    if keys.just_pressed(KeyCode::Space) {
        next_state.set(GameState::Intro);
    }
}

fn spawn_intro(mut commands: Commands, font: Res<PixelFont>, mut writer: ResMut<Typewriter>) {
    *writer = Typewriter::default();
    commands
        .spawn((black_screen(), IntroScreen))
        .with_children(|screen| {
            screen
                .spawn(Node {
                    width: px(900),
                    height: px(220),
                    ..default()
                })
                .with_children(|area| {
                    area.spawn((
                        Text::new(""),
                        text_font(&font, STORY_SIZE),
                        TextColor(Color::WHITE),
                        TypedText,
                    ))
                    .with_child((
                        TextSpan::new(STORY[0]),
                        text_font(&font, STORY_SIZE),
                        TextColor(Color::NONE),
                        HiddenText,
                    ));
                });
            screen.spawn((
                Text::new("Space: next    Esc: skip"),
                text_font(&font, 12.),
                TextColor(Color::srgb(0.45, 0.45, 0.45)),
            ));
        });
}

fn run_intro(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut writer: ResMut<Typewriter>,
    mut typed: Single<&mut Text, With<TypedText>>,
    mut hidden: Single<&mut TextSpan, With<HiddenText>>,
    mut next_state: ResMut<NextState<GameState>>,
    mut commands: Commands,
    sound: Res<TypeSound>,
) {
    let mut done = keys.just_pressed(KeyCode::Escape);
    let length = STORY[writer.screen].chars().count() as f32;

    if keys.just_pressed(KeyCode::Space) {
        if writer.typed < length {
            writer.typed = length; // finish this screen
        } else if writer.screen + 1 < STORY.len() {
            writer.screen += 1;
            writer.typed = 0.;
        } else {
            done = true;
        }
    } else {
        let before = writer.typed as usize;
        writer.typed += CHARS_PER_SECOND * time.delta_secs();
        play_type_sound(&mut commands, &sound, STORY[writer.screen], before, writer.typed as usize);
    }

    if done {
        next_state.set(GameState::Controls);
        return;
    }

    let line = STORY[writer.screen];
    let split = line
        .char_indices()
        .nth(writer.typed as usize)
        .map_or(line.len(), |(i, _)| i);
    typed.0 = line[..split].to_string();
    hidden.0 = line[split..].to_string();
}

// A button near the bottom of the win screen that starts a new run from Level 1
fn spawn_play_again(mut commands: Commands, font: Res<PixelFont>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                bottom: px(80),
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(100),
            PlayAgain,
        ))
        .with_children(|row| {
            row.spawn((
                Button,
                Node {
                    padding: UiRect::axes(px(28), px(18)),
                    ..default()
                },
                BackgroundColor(GOLD),
            ))
            .with_children(|button| {
                button.spawn((
                    Text::new("Play again"),
                    text_font(&font, PROMPT_SIZE),
                    TextColor(Color::BLACK),
                ));
            })
            .observe(
                |_: On<Activate>,
                 mut active: ResMut<ActiveLevel>,
                 mut current: ResMut<CurrentLevel>,
                 mut next_state: ResMut<NextState<GameState>>| {
                    start_level(LevelId::One, &mut active, &mut current, &mut next_state);
                },
            );
        });
}

fn load_type_sound(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut loading_assets: ResMut<LoadingAssets>,
) {
    let sound: Handle<AudioSource> = asset_server.load("sounds/ui/type.ogg");
    loading_assets.0.push(sound.clone().untyped());
    commands.insert_resource(TypeSound(sound));
}

// One click each time a new letter appears. `before` and `after` count the letters shown.
pub fn play_type_sound(
    commands: &mut Commands,
    sound: &TypeSound,
    line: &str,
    before: usize,
    after: usize,
) {
    let new_letter = line
        .chars()
        .take(after)
        .skip(before)
        .any(|c| !c.is_whitespace());
    if new_letter {
        commands.spawn((AudioPlayer(sound.0.clone()), PlaybackSettings::DESPAWN));
    }
}