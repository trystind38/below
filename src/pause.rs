use bevy::{
    audio::{AudioSinkPlayback, GlobalVolume, Volume},
    input::InputSystems,
    prelude::*,
    ui_widgets::{Activate, Button},
};

use crate::{
    GameState,
    intro::PixelFont,
    level::ActiveLevel,
    level_progress::{CurrentLevel, LevelId, start_level},
    loading::despawn_with,
};

const CONTROLS: &str = "\
MOVE          A / D  or  Left / Right
JUMP          Space  or  Up
FAST FALL     S  or  Down (in the air)
AIM           Mouse
SHOOT         Hold left click
NORMAL SHOT   1
HEAVY SHOT    2  (more damage, slower)
RAPID SHOT    3  (faster, less damage)
SHINING ROAD  Q
LIGHT BURST   W
PHOTON FIELD  E
PAUSE         Esc

Three deaths and it's game over.
Stomp the small enemies by landing on them.
Lamps save your place and heal you once.
The gold meter fills over time and powers Q, W and E.
Shining Road: a beam that scares enemies (90% meter).
Light Burst: kills enemies on screen (full meter,
  plus over 90% health, which it uses up).
Photon Forcefield: halves damage, then leaves you
  weak for a few seconds (75% meter).";

const GOLD: Color = Color::srgb(1., 0.82, 0.25);

#[derive(Resource, Default)]
struct Paused(bool);

// level is 0 to 10. applied is the last level above zero, which the sounds are set to.
#[derive(Resource)]
struct VolumeSetting {
    level: u32,
    applied: u32,
}

#[derive(Component)]
struct VolumeLabel;

#[derive(Component)]
struct ControlsScreen;

#[derive(Component)]
struct PauseScreen;

pub struct PausePlugin;
impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Paused>()
            .insert_resource(VolumeSetting {
                level: 10,
                applied: 10,
            })
            .add_systems(Update, (mute_new_sounds, label_volume))
            .add_systems(OnEnter(GameState::Controls), spawn_controls)
            .add_systems(Update, leave_controls.run_if(in_state(GameState::Controls)))
            .add_systems(OnExit(GameState::Controls), despawn_with::<ControlsScreen>)
            .add_systems(
                PreUpdate,
                toggle_pause
                    .after(InputSystems)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(
                OnExit(GameState::Playing),
                (unpause, despawn_with::<PauseScreen>),
            );
    }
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

fn screen(background: Color) -> (Node, BackgroundColor, GlobalZIndex) {
    (
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(14),
            ..default()
        },
        BackgroundColor(background),
        GlobalZIndex(200),
    )
}

fn button() -> (Button, Node, BackgroundColor) {
    (
        Button,
        Node {
            padding: UiRect::axes(px(28), px(16)),
            ..default()
        },
        BackgroundColor(GOLD),
    )
}

// ---------- controls page, shown after the intro ----------

fn spawn_controls(mut commands: Commands, font: Res<PixelFont>) {
    commands
        .spawn((screen(Color::BLACK), ControlsScreen))
        .with_children(|page| {
            page.spawn(text(&font, "Controls", 36., GOLD));
            page.spawn(text(&font, CONTROLS, 16., Color::WHITE));
            page.spawn(text(&font, "Press space to begin", 16., GOLD));
        });
}

fn leave_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut active: ResMut<ActiveLevel>,
    mut current: ResMut<CurrentLevel>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keys.just_pressed(KeyCode::Space) {
        start_level(LevelId::One, &mut active, &mut current, &mut next_state);
    }
}

// ---------- pause menu ----------

// Runs right after input is read. While paused, game time stops and the rest of the game
// sees no keys or clicks. The menu buttons still work.
fn toggle_pause(
    mut commands: Commands,
    mut paused: ResMut<Paused>,
    mut time: ResMut<Time<Virtual>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    font: Res<PixelFont>,
    screens: Query<Entity, With<PauseScreen>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        paused.0 = !paused.0;
        if paused.0 {
            time.pause();
            spawn_pause(&mut commands, &font);
        } else {
            time.unpause();
            for entity in &screens {
                commands.entity(entity).despawn();
            }
        }
    }

    if paused.0 {
        keys.reset_all();
        mouse.reset_all();
    }
}

fn spawn_pause(commands: &mut Commands, font: &PixelFont) {
    commands
        .spawn((screen(Color::srgba(0., 0., 0., 0.88)), PauseScreen))
        .with_children(|page| {
            page.spawn(text(font, "Paused", 36., GOLD));
            page.spawn(text(font, CONTROLS, 14., Color::WHITE));
            page.spawn(button())
                .with_children(|b| {
                    b.spawn(text(font, "Resume", 18., Color::BLACK));
                })
                .observe(
                    |_: On<Activate>,
                     mut commands: Commands,
                     mut paused: ResMut<Paused>,
                     mut time: ResMut<Time<Virtual>>,
                     screens: Query<Entity, With<PauseScreen>>| {
                        paused.0 = false;
                        time.unpause();
                        for entity in &screens {
                            commands.entity(entity).despawn();
                        }
                    },
                );
            page.spawn(Node {
                column_gap: px(20),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|row| {
                row.spawn(button())
                    .with_children(|b| {
                        b.spawn(text(font, "-", 18., Color::BLACK));
                    })
                    .observe(
                        |_: On<Activate>,
                         setting: ResMut<VolumeSetting>,
                         global: ResMut<GlobalVolume>,
                         sinks: Query<&mut AudioSink>| {
                            change_volume(-1, setting, global, sinks);
                        },
                    );
                row.spawn((text(font, "", 16., Color::WHITE), VolumeLabel));
                row.spawn(button())
                    .with_children(|b| {
                        b.spawn(text(font, "+", 18., Color::BLACK));
                    })
                    .observe(
                        |_: On<Activate>,
                         setting: ResMut<VolumeSetting>,
                         global: ResMut<GlobalVolume>,
                         sinks: Query<&mut AudioSink>| {
                            change_volume(1, setting, global, sinks);
                        },
                    );
            });
            page.spawn(button())
                .with_children(|b| {
                    b.spawn(text(font, "Quit game", 18., Color::BLACK));
                })
                .observe(|_: On<Activate>, mut exit: MessageWriter<AppExit>| {
                    exit.write(AppExit::Success);
                });
        });
}

// ---------- volume ----------

fn change_volume(
    step: i32,
    mut setting: ResMut<VolumeSetting>,
    mut global: ResMut<GlobalVolume>,
    mut sinks: Query<&mut AudioSink>,
) {
    setting.level = setting.level.saturating_add_signed(step).min(10);
    if setting.level == 0 {
        for mut sink in &mut sinks {
            sink.mute();
        }
        return;
    }

    // Scale what's already playing, so quieter sounds stay quieter than loud ones
    let ratio = setting.level as f32 / setting.applied as f32;
    setting.applied = setting.level;
    *global = GlobalVolume::new(Volume::Linear(setting.level as f32 / 10.));
    for mut sink in &mut sinks {
        let volume = sink.volume().to_linear() * ratio;
        sink.set_volume(Volume::Linear(volume));
        sink.unmute();
    }
}

fn mute_new_sounds(setting: Res<VolumeSetting>, mut sinks: Query<&mut AudioSink, Added<AudioSink>>) {
    if setting.level == 0 {
        for mut sink in &mut sinks {
            sink.mute();
        }
    }
}

fn label_volume(setting: Res<VolumeSetting>, mut labels: Query<&mut Text, With<VolumeLabel>>) {
    for mut label in &mut labels {
        label.0 = format!("Volume {}%", setting.level * 10);
    }
}

fn unpause(mut paused: ResMut<Paused>, mut time: ResMut<Time<Virtual>>) {
    paused.0 = false;
    time.unpause();
}