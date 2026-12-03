//! The mode's screens, in bevy_ui since FrameXML is off: the class and hero pick, the in-run HUD,
//! the level-up cards, pause, and the results.

use std::collections::HashMap;

use benilla_ui::script::nameplate;
use benilla_world::view::WorldCamera;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::ui_render::ui_material::{MaterialNode, UiMaterial};
use bevy::window::PrimaryWindow;

use super::data::{self, AbilityDef, Effect, Kind, PassiveDef, Stat};
use super::hero::{self, Hero};
use super::minimap::{self, MiniMap};
use super::{AreaMode, Owned, Phase, Rng, Run, Selection, Stats};

const GOLD: Color = Color::srgb(1.0, 0.82, 0.0);
/// The mobility button's edge, an action button's 36 units.
const MOBILITY_SIZE: f32 = 40.0;
const EDGE: Color = Color::srgb(0.55, 0.45, 0.25);
const BUTTON: Color = Color::srgba(0.18, 0.06, 0.04, 0.95);
const BUTTON_HOT: Color = Color::srgba(0.36, 0.12, 0.06, 0.98);
const DIM: Color = Color::srgb(0.6, 0.6, 0.6);
pub(super) const DIM_GREY: Color = DIM;
pub(super) const GOLD_TONE: Color = GOLD;

#[derive(Component)]
pub(super) struct MenuRoot;
#[derive(Component)]
pub(super) struct HudRoot;
#[derive(Component)]
pub(super) struct LevelUpRoot;
#[derive(Component)]
pub(super) struct PauseRoot;
#[derive(Component)]
pub(super) struct OverRoot;
#[derive(Component)]
pub(super) struct XpBar;
#[derive(Component)]
pub(super) struct XpFill;
#[derive(Component)]
pub(super) struct XpText;
#[derive(Component)]
pub(super) struct LevelText;
#[derive(Component)]
pub(super) struct TimerText;
/// Local mod (VISION 13.8): the header plate's styled parts after the title, in order.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum HeaderPart {
    Tier,
    Mods,
    Status,
    Objective,
}

/// Local mod (VISION 13.8): what the header plate says, part by part.
#[derive(Default, Debug, PartialEq)]
pub(super) struct HeaderParts {
    pub title: String,
    pub tier: String,
    /// Gold on a road, green in town.
    pub town: bool,
    pub mods: String,
    pub status: String,
    /// The status is the boss-slain line (green).
    pub won: bool,
    pub objective: String,
}

/// Header colours: the title, the tier on a road and in town, modifiers, status, a won map, the
/// objective.
const HEAD_TITLE: Color = Color::srgb(0.96, 0.93, 0.86);
const HEAD_TIER: Color = Color::srgb(1.0, 0.82, 0.25);
const HEAD_TOWN: Color = Color::srgb(0.55, 0.9, 0.55);
const HEAD_MODS: Color = Color::srgb(1.0, 0.6, 0.25);
const HEAD_STATUS: Color = Color::srgb(0.78, 0.76, 0.72);
const HEAD_WON: Color = Color::srgb(0.45, 1.0, 0.45);
const HEAD_OBJECTIVE: Color = Color::srgb(0.95, 0.85, 0.55);

/// The text of one header span and its colour; lines after the title start with a newline, and an
/// empty part draws nothing.
pub(super) fn header_span(parts: &HeaderParts, part: HeaderPart) -> (String, Color) {
    let line = |s: &str| if s.is_empty() { String::new() } else { format!("\n{s}") };
    match part {
        HeaderPart::Tier => (parts.tier.clone(), if parts.town { HEAD_TOWN } else { HEAD_TIER }),
        HeaderPart::Mods => (line(&parts.mods), HEAD_MODS),
        HeaderPart::Status => (line(&parts.status), if parts.won { HEAD_WON } else { HEAD_STATUS }),
        HeaderPart::Objective => (line(&parts.objective), HEAD_OBJECTIVE),
    }
}
#[derive(Component)]
pub(super) struct KillText;
#[derive(Component)]
pub(super) struct HpFrame;
#[derive(Component)]
pub(super) struct HpBar;
#[derive(Component)]
pub(super) struct HpLevelSeat;
#[derive(Component)]
pub(super) struct HpLevel;
#[derive(Component)]
pub(super) struct HpFill;
#[derive(Component)]
pub(super) struct ShieldFill;
#[derive(Component)]
pub(super) struct BannerText;

/// Local mod (VISION 13.3): the banner's backing, and the trail lines under it.
#[derive(Component)]
pub(super) struct BannerBox;
#[derive(Component)]
pub(super) struct BannerTrail(pub usize);
#[derive(Component)]
pub(super) struct AbilityRow;
#[derive(Component)]
pub(super) struct PassiveRow;
#[derive(Component)]
pub(super) struct OfferRow;
/// The line under LEVEL UP: which level this is.
#[derive(Component)]
pub(super) struct LevelUpSub;
/// Local mod: bottom-center `[E]` prompt button when near a Portal / Merchant / Stash.
#[derive(Component)]
pub(super) struct InteractPrompt;
#[derive(Component)]
pub(super) struct InteractPromptText;
/// Local mod: bottom-right `[T]` Recall to Town button while out on the road.
#[derive(Component)]
pub(super) struct TownBtn;

/// A radial cooldown sweep over one ability icon: `sweep` is the remaining fraction
/// (1.0 = just cast, 0.0 = ready), drawn by `ui_sweep.wgsl`.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(super) struct SweepUiMaterial {
    #[uniform(0)]
    pub(super) sweep: f32,
}

impl UiMaterial for SweepUiMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://benilla_app/shaders/ui_sweep.wgsl".into()
    }
}

/// The cooldown overlay on one ability slot, driven every frame.
#[derive(Component)]
pub(super) struct AbilitySweep {
    handle: Handle<SweepUiMaterial>,
    index: usize,
}

/// The class mobility's action button, bottom centre over the XP bar; shown once it is learned.
#[derive(Component)]
pub(super) struct MobilitySlot;
#[derive(Component)]
pub(super) struct MobilityIcon;
#[derive(Component)]
pub(super) struct MobilitySweep(Handle<SweepUiMaterial>);
#[derive(Component)]
pub(super) struct OverTitle;
#[derive(Component)]
pub(super) struct OverStats;
#[derive(Component)]
pub(super) struct OverLine;
#[derive(Component)]
pub(super) struct OverStat(usize);

/// An icon slot filled from the spell's `SpellIcon` once the client data is up.
#[derive(Component)]
pub(super) struct SpellIcon(pub(super) u32);
#[derive(Component)]
pub(super) struct IconDone;

/// A FrameXML `Texture` region: a client art file, its `TexCoords` (left, right, top, bottom) and
/// vertex colour, drawn once the archives are readable.
#[derive(Component)]
pub(super) struct UiArt {
    path: &'static str,
    coords: [f32; 4],
    tint: Color,
}

impl UiArt {
    pub(super) fn crop(path: &'static str, coords: [f32; 4]) -> Self {
        Self {
            path,
            coords,
            tint: Color::WHITE,
        }
    }

    pub(super) fn tinted(path: &'static str, tint: Color) -> Self {
        Self {
            path,
            coords: [0.0, 1.0, 0.0, 1.0],
            tint,
        }
    }
}

#[derive(Component)]
pub(super) struct ArtDone;

/// What an icon slot's tooltip describes: an index into the run's abilities or passives.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum TipFor {
    Ability(usize),
    Passive(usize),
    Mobility,
    /// Local mod: the character screen's slots and tree nodes.
    Gear(usize),
    Skill(usize),
    Bag(usize),
    Node(usize),
    /// Local mod: skill catalog row in the Dev/Admin panel.
    AdminSkill(&'static str),
    /// Local mod: Merchant, Stash, and Support Gem slots.
    Merchant(usize),
    Stash(usize),
    Support(super::gems::SupportKind),
    /// Local mod (VISION 9.2): a socketed gem (skill slot, socket), with its quality.
    Socket(usize, usize),
    /// Local mod: a potion belt slot.
    Potion(usize),
}

/// The one `GameTooltip`, and the column its lines go in.
#[derive(Component)]
pub(super) struct GameTooltip;
#[derive(Component)]
pub(super) struct TipBody;

#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum UiAction {
    Resume,
    MainMenu,
    Quit,
    /// Local mod: resurrect hero in Town Sanctuary without losing gear/gold/stash.
    RespawnTown,
    /// Local mod: click `[E]` prompt to interact.
    Interact,
    /// Local mod: click `[T]` button to recall to Town Sanctuary.
    RecallTown,
    /// Local mod: erase this class's save and start it over from the menu.
    NewCharacter,
}

/// The colour a button returns to when not hovered.
#[derive(Component)]
pub(super) struct BaseColor(Color);

#[derive(Clone, Copy)]
pub(super) enum Choice {
    NewAbility(&'static AbilityDef),
    Upgrade(usize),
    NewPassive(&'static PassiveDef),
    UpPassive(usize),
    Heal,
}

/// The level-up cards on offer.
#[derive(Resource, Default)]
pub(super) struct Offer {
    choices: Vec<Choice>,
}

impl Offer {
    pub(super) fn len(&self) -> usize {
        self.choices.len()
    }

    pub(super) fn choices(&self) -> &[Choice] {
        &self.choices
    }
}

#[derive(Resource)]
pub(super) struct HudFont(pub(super) Handle<Font>);

pub(super) fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn text(font: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont {
            font: font.clone(),
            font_size: size,
            ..default()
        },
        TextColor(color),
        TextShadow {
            offset: Vec2::splat(1.5),
            color: Color::BLACK,
        },
    )
}

pub(super) fn text_bundle(
    font: &Handle<Font>,
    s: impl Into<String>,
    size: f32,
    color: Color,
) -> impl Bundle {
    text(font, s, size, color)
}

pub(super) fn centered_bundle(
    font: &Handle<Font>,
    s: impl Into<String>,
    size: f32,
    color: Color,
) -> impl Bundle {
    centered(font, s, size, color)
}

fn centered(font: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        text(font, s, size, color),
        TextLayout::new_with_justify(Justify::Center),
    )
}

fn button(action: UiAction, base: Color) -> impl Bundle {
    edged_button(action, base, EDGE)
}

fn edged_button(action: UiAction, base: Color, edge: Color) -> impl Bundle {
    (
        Button,
        action,
        BaseColor(base),
        BackgroundColor(base),
        BorderColor::all(edge),
    )
}

fn icon(spell: u32, size: f32) -> impl Bundle {
    (
        Node {
            width: Val::Px(size),
            height: Val::Px(size),
            ..default()
        },
        ImageNode {
            color: Color::srgba(0.0, 0.0, 0.0, 0.6),
            ..default()
        },
        SpellIcon(spell),
    )
}

fn spell_name(spells: Option<&crate::ui_action::Spells>, spell: u32, fallback: &str) -> String {
    spells
        .and_then(|s| s.catalog.get(spell))
        .map(|d| d.name.clone())
        .unwrap_or_else(|| fallback.replace('_', " "))
}

pub(super) fn setup_hud(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut sweeps_init: ResMut<Assets<SweepUiMaterial>>,
    mut fills: ResMut<Assets<super::fill::FillMaterial>>,
) {
    let font = crate::char_select::wow_font(&asset_server);
    let number_font: Handle<Font> = asset_server.load("mpq://Fonts/ARIALN.ttf");
    commands.insert_resource(HudFont(font.clone()));
    let f = &font;
    let map = MiniMap::new(&mut images);

    // --- The in-run HUD. ---
    commands
        .spawn((
            HudRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            GlobalZIndex(400),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            // `MainMenuExpBar`, 1024×13 at the bottom centre. The reference stacks it on the
            // 40-unit action bar; with no action bar here it rests on the screen's edge.
            root.spawn((
                XpBar,
                Interaction::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    bottom: Val::Px(0.0),
                    margin: UiRect::left(Val::Px(-512.0)),
                    width: Val::Px(1024.0),
                    height: Val::Px(13.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
            ))
            .with_children(|bar| {
                bar.spawn((
                    XpFill,
                    Node {
                        width: Val::Percent(0.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    ImageNode {
                        color: Color::NONE,
                        ..default()
                    },
                    UiArt::tinted(
                        "Interface\\TargetingFrame\\UI-StatusBar",
                        Color::srgb(0.58, 0.0, 0.55),
                    ),
                ));
                // `MainMenuXPBarTexture0`..`3`: the segment rules, 256×10 on the bar's top.
                for (i, top) in [0.792_968_75, 0.542_968_75, 0.292_968_75, 0.042_968_75]
                    .into_iter()
                    .enumerate()
                {
                    bar.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(256.0 * i as f32),
                            top: Val::Px(0.0),
                            width: Val::Px(256.0),
                            height: Val::Px(10.0),
                            ..default()
                        },
                        ImageNode {
                            color: Color::NONE,
                            ..default()
                        },
                        UiArt::crop(
                            "Interface\\MainMenuBar\\UI-MainMenuBar-Dwarf",
                            [0.0, 1.0, top, top + 0.039_062_5],
                        ),
                    ));
                }
                // `MainMenuBarExpText`, `TextStatusBarText` centred one unit up, shown on hover.
                bar.spawn(Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    top: Val::Px(-1.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|n| {
                    n.spawn((
                        XpText,
                        Text::new(""),
                        TextFont {
                            font: number_font.clone(),
                            font_size: 14.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                        TextShadow {
                            offset: Vec2::new(1.0, 1.0),
                            color: Color::BLACK,
                        },
                        TextLayout::new(Justify::Center, LineBreak::NoWrap),
                        Visibility::Hidden,
                    ));
                });
            });
            minimap::spawn_cluster(root, f, &map);
            // The mobility button: a 36-unit action slot in `UI-Quickslot2`, its key over it.
            root.spawn((
                MobilitySlot,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    bottom: Val::Px(24.0),
                    margin: UiRect::left(Val::Px(-MOBILITY_SIZE / 2.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(2.0),
                    display: Display::None,
                    ..default()
                },
            ))
            .with_children(|col| {
                col.spawn(centered(f, "F", 18.0, Color::WHITE));
                col.spawn((
                    Node {
                        width: Val::Px(MOBILITY_SIZE),
                        height: Val::Px(MOBILITY_SIZE),
                        ..default()
                    },
                    Interaction::default(),
                    TipFor::Mobility,
                ))
                .with_children(|slot| {
                    // `UI-Quickslot2` is the empty slot's 64×64 frame, the button 36 inside it.
                    slot.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(-MOBILITY_SIZE * 0.42),
                            top: Val::Px(-MOBILITY_SIZE * 0.42),
                            width: Val::Px(MOBILITY_SIZE * 1.84),
                            height: Val::Px(MOBILITY_SIZE * 1.84),
                            ..default()
                        },
                        ImageNode {
                            color: Color::NONE,
                            ..default()
                        },
                        UiArt::crop("Interface\\Buttons\\UI-Quickslot2", [0.0, 1.0, 0.0, 1.0]),
                    ));
                    slot.spawn((
                        MobilityIcon,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        ImageNode {
                            color: Color::srgba(0.0, 0.0, 0.0, 0.6),
                            ..default()
                        },
                    ));
                    let handle = sweeps_init.add(SweepUiMaterial { sweep: 0.0 });
                    slot.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        MaterialNode(handle.clone()),
                        MobilitySweep(handle),
                    ));
                });
            });
            // Local mod: bottom-centre [E] Interact Prompt when standing near Portal / Merchant / Stash.
            root.spawn((
                InteractPrompt,
                edged_button(UiAction::Interact, Color::srgba(0.08, 0.05, 0.03, 0.94), GOLD),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    bottom: Val::Px(88.0),
                    width: Val::Px(320.0),
                    margin: UiRect::left(Val::Px(-160.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    display: Display::None,
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_children(|p| {
                p.spawn((InteractPromptText, centered(f, "[E] Interact", 14.0, GOLD)));
            });
            // Local mod: bottom-right Recall Town [T] button while on the road.
            root.spawn((
                TownBtn,
                edged_button(UiAction::RecallTown, BUTTON, EDGE),
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(14.0),
                    bottom: Val::Px(24.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    display: Display::None,
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_children(|b| {
                b.spawn(text(f, "Recall Town [T]", 13.0, GOLD));
            });
            root.spawn(Node {
                width: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(10.0)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexStart,
                ..default()
            })
            .with_children(|row| {
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    width: Val::Px(300.0),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn((
                        AbilityRow,
                        Node {
                            column_gap: Val::Px(4.0),
                            ..default()
                        },
                    ));
                    col.spawn((
                        PassiveRow,
                        Node {
                            column_gap: Val::Px(4.0),
                            ..default()
                        },
                    ));
                });
                // Area header, with the level and kill/gold count on one line under it. Local mod
                // (VISION 13.8): on a plate, the title big and the rest in smaller styled lines.
                row.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(3.0),
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.02, 0.015, 0.01, 0.62)),
                    BorderColor::all(Color::srgba(0.55, 0.45, 0.25, 0.7)),
                ))
                .with_children(|col| {
                    col.spawn((TimerText, centered(f, "Town Sanctuary", 20.0, HEAD_TITLE)))
                        .with_children(|t| {
                            for (part, size) in [
                                (HeaderPart::Tier, 20.0),
                                (HeaderPart::Mods, 13.0),
                                (HeaderPart::Status, 13.0),
                                (HeaderPart::Objective, 13.0),
                            ] {
                                t.spawn((
                                    part,
                                    TextSpan::new(""),
                                    TextFont {
                                        font: f.clone(),
                                        font_size: size,
                                        ..default()
                                    },
                                    TextColor(HEAD_TIER),
                                ));
                            }
                        });
                    col.spawn(Node {
                        column_gap: Val::Px(14.0),
                        ..default()
                    })
                    .with_children(|line| {
                        line.spawn((LevelText, text(f, "Level 1", 14.0, GOLD)));
                        line.spawn((KillText, text(f, "Kills 0", 14.0, Color::WHITE)));
                    });
                });
                // The minimap cluster's column.
                row.spawn(Node {
                    width: Val::Px(300.0),
                    ..default()
                });
            });
            // Local mod (VISION 13.3): the banner on a dark backing that hugs the text, and a trail
            // of up to two overwritten banners under it (`feel::banner_trail`).
            root.spawn(Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(17.0),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(|n| {
                n.spawn((
                    BannerBox,
                    Node {
                        display: Display::None,
                        max_width: Val::Percent(60.0),
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(5.0)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.02, 0.015, 0.01, 0.62)),
                ))
                .with_children(|b| {
                    b.spawn((BannerText, centered(f, "", 22.0, GOLD)));
                });
                for k in 0..2 {
                    n.spawn((
                        BannerTrail(k),
                        Node {
                            display: Display::None,
                            max_width: Val::Percent(50.0),
                            padding: UiRect::axes(Val::Px(10.0), Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.02, 0.015, 0.01, 0.4)),
                        centered(f, "", 15.0, GOLD),
                    ));
                }
            });
            // The hero's health as a nameplate (`CGNamePlateFrame`): the bar under the border that
            // caps it, the level in the border's seat; [`hero_plate`] sizes and seats it.
            let absolute = || Node {
                position_type: PositionType::Absolute,
                ..default()
            };
            let unpainted = || ImageNode {
                color: Color::NONE,
                ..default()
            };
            let [r, g, b, _] = crate::vplates::PLATE_FRIENDLY;
            root.spawn((HpFrame, absolute(), Visibility::Hidden))
                .with_children(|plate| {
                    plate.spawn((HpBar, absolute())).with_children(|bar| {
                        bar.spawn((
                            HpFill,
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            unpainted(),
                            UiArt::tinted(nameplate::BAR_FILL_TEXTURE, Color::srgb(r, g, b)),
                        ));
                        bar.spawn((
                            ShieldFill,
                            Node {
                                width: Val::Percent(0.0),
                                height: Val::Percent(100.0),
                                ..absolute()
                            },
                            unpainted(),
                            UiArt::tinted(
                                nameplate::BAR_FILL_TEXTURE,
                                Color::srgba(0.85, 0.9, 1.0, 0.75),
                            ),
                        ));
                    });
                    plate.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..absolute()
                        },
                        unpainted(),
                        UiArt::crop(nameplate::BORDER_TEXTURE, [0.0, 1.0, 0.0, 1.0]),
                    ));
                    let [r, g, b, _] = crate::vplates::CON_YELLOW;
                    plate
                        .spawn((
                            HpLevelSeat,
                            Node {
                                width: Val::Px(0.0),
                                height: Val::Px(0.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                overflow: Overflow::visible(),
                                ..absolute()
                            },
                        ))
                        .with_children(|seat| {
                            seat.spawn((
                                HpLevel,
                                Text::new("1"),
                                TextFont {
                                    font: f.clone(),
                                    font_size: 11.0,
                                    ..default()
                                },
                                TextColor(Color::srgb(r, g, b)),
                                TextShadow {
                                    offset: Vec2::new(1.0, 1.0),
                                    color: Color::BLACK,
                                },
                                TextLayout::new(Justify::Center, LineBreak::NoWrap),
                            ));
                        });
                });
        });
    commands.insert_resource(map);

    // --- The run's pick screen; [`super::menu`] builds into it once the glue art is in. ---
    commands.spawn((
        MenuRoot,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        GlobalZIndex(410),
        bevy::ui::FocusPolicy::Pass,
    ));

    // --- Level up. ---
    commands
        .spawn((
            LevelUpRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(18.0),
                ..default()
            },
            // A dark vignette closing in on the cards, a slow golden light at its heart (the
            // 1400-unit burst's radius over the 768-unit canvas).
            MaterialNode(
                fills.add(
                    super::fill::FillMaterial::radial(
                        Color::srgba(0.04, 0.025, 0.0, 0.72),
                        Color::srgba(0.0, 0.0, 0.0, 0.9),
                    )
                    .with_glow(
                        Color::srgba(1.0, 0.75, 0.25, 0.22),
                        Vec2::splat(0.5),
                        Vec2::splat(700.0 / 768.0),
                    ),
                ),
            ),
            GlobalZIndex(420),
            Visibility::Hidden,
            // The build's icons stay hoverable under the cards.
            bevy::ui::FocusPolicy::Pass,
        ))
        .with_children(|root| {
            // The slow golden burst behind everything.
            root.spawn((
                super::cards::Rays,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(1400.0),
                    height: Val::Px(1400.0),
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    margin: UiRect::new(
                        Val::Px(-700.0),
                        Val::Px(0.0),
                        Val::Px(-700.0),
                        Val::Px(0.0),
                    ),
                    ..default()
                },
                BackgroundGradient(vec![
                    Gradient::Conic(ConicGradient::new(
                        UiPosition::CENTER,
                        (0..24)
                            .map(|i| {
                                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                                let on = i % 2 == 0;
                                AngularColorStop::new(
                                    if on {
                                        Color::srgba(1.0, 0.8, 0.3, 0.07)
                                    } else {
                                        Color::srgba(1.0, 0.8, 0.3, 0.0)
                                    },
                                    a,
                                )
                            })
                            .collect(),
                    )),
                ]),
                UiTransform::default(),
                bevy::ui::FocusPolicy::Pass,
            ));
            root.spawn(centered(f, "LEVEL UP", 52.0, GOLD));
            root.spawn((
                LevelUpSub,
                centered(f, "Choose your power", 16.0, Color::srgb(0.85, 0.78, 0.6)),
            ));
            root.spawn((
                OfferRow,
                Node {
                    column_gap: Val::Px(22.0),
                    // Room for a hovered card's lift.
                    margin: UiRect::new(Val::ZERO, Val::ZERO, Val::Px(28.0), Val::Px(16.0)),
                    ..default()
                },
            ));
            root.spawn(centered(f, "Click a card, or press 1, 2 or 3", 14.0, DIM));
        });

    // --- Pause. ---
    commands
        .spawn((
            PauseRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            GlobalZIndex(430),
            Visibility::Hidden,
            bevy::ui::FocusPolicy::Pass,
        ))
        .with_children(|root| {
            root.spawn(centered(f, "Paused", 46.0, GOLD));
            for (label, action) in [
                ("Resume", UiAction::Resume),
                ("Abandon run", UiAction::MainMenu),
                ("New character (erase save)", UiAction::NewCharacter),
                ("Quit game", UiAction::Quit),
            ] {
                root.spawn((
                    button(action, BUTTON),
                    Node {
                        width: Val::Px(300.0),
                        justify_content: JustifyContent::Center,
                        padding: UiRect::axes(Val::Px(20.0), Val::Px(8.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                ))
                .with_children(|b| {
                    b.spawn(text(f, label, 20.0, Color::WHITE));
                });
            }
        });

    // --- Results. ---
    commands
        .spawn((
            OverRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(14.0),
                ..default()
            },
            MaterialNode(fills.add(super::fill::FillMaterial::radial(
                Color::srgba(0.07, 0.02, 0.0, 0.8),
                Color::srgba(0.0, 0.0, 0.0, 0.94),
            ))),
            GlobalZIndex(440),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((OverTitle, centered(f, "", 64.0, GOLD)));
            root.spawn((
                OverLine,
                centered(f, "", 18.0, Color::srgb(0.85, 0.78, 0.6)),
            ));
            // The run in numbers, one tile each.
            root.spawn(Node {
                column_gap: Val::Px(12.0),
                margin: UiRect::vertical(Val::Px(14.0)),
                ..default()
            })
            .with_children(|row| {
                for (i, label) in ["Survived", "Level", "Kills", "Damage", "Bosses"]
                    .into_iter()
                    .enumerate()
                {
                    row.spawn((
                        Node {
                            width: Val::Px(128.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            padding: UiRect::axes(Val::Px(10.0), Val::Px(12.0)),
                            row_gap: Val::Px(4.0),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundGradient::from(LinearGradient::to_bottom(vec![
                            ColorStop::percent(Color::srgba(0.2, 0.14, 0.05, 0.92), 0.0),
                            ColorStop::percent(Color::srgba(0.04, 0.03, 0.02, 0.94), 100.0),
                        ])),
                        BorderColor::all(EDGE),
                    ))
                    .with_children(|tile| {
                        tile.spawn((OverStat(i), centered(f, "", 26.0, Color::WHITE)));
                        tile.spawn(centered(f, label, 12.0, DIM));
                    });
                }
            });
            root.spawn((OverStats, centered(f, "", 15.0, DIM)));
            root.spawn((
                edged_button(UiAction::RespawnTown, BUTTON, Color::srgb(0.25, 0.85, 0.35)),
                Node {
                    width: Val::Px(260.0),
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(Val::Px(20.0), Val::Px(11.0)),
                    margin: UiRect::top(Val::Px(8.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    ..default()
                },
            ))
            .with_children(|b| {
                b.spawn(text(f, "Respawn in Town (-10% gold, some XP)", 21.0, Color::srgb(0.3, 1.0, 0.45)));
            });
            root.spawn((
                edged_button(UiAction::MainMenu, BUTTON, GOLD),
                Node {
                    width: Val::Px(260.0),
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(Val::Px(20.0), Val::Px(9.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    ..default()
                },
                BoxShadow::new(
                    Color::srgba(1.0, 0.7, 0.2, 0.35),
                    Val::Px(0.0),
                    Val::Px(0.0),
                    Val::Px(0.0),
                    Val::Px(16.0),
                ),
            ))
            .with_children(|b| {
                b.spawn(text(f, "New Character / Menu", 18.0, GOLD));
            });
            root.spawn((
                button(UiAction::Quit, Color::NONE),
                Node {
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(Val::Px(16.0), Val::Px(6.0)),
                    ..default()
                },
            ))
            .with_children(|b| {
                b.spawn(text(f, "Quit game", 15.0, DIM));
            });
        });
}

/// The menu's hero is the run's hero: respawned whenever the pick changes, standing in Town Sanctuary.
pub(super) fn menu_preview(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    selection: Res<Selection>,
    mut run: ResMut<Run>,
    layouts: Res<super::layout::ZoneLayouts>,
    heroes: Query<Entity, With<Hero>>,
    world: benilla_world::world_point::WorldPoint,
    mut shown: Local<Option<(usize, u32, usize)>>,
) {
    if *phase.get() != Phase::Menu {
        return;
    }
    let want = selection
        .class
        .zip(selection.look.and_then(|i| selection.looks.get(i)).copied());
    let key = want.map(|(c, l)| (c, l.0, selection.stage));
    if key == *shown && (key.is_none() || !heroes.is_empty()) {
        return;
    }
    for e in &heroes {
        commands.entity(e).despawn();
    }
    *shown = key;
    let Some((class, (display, race, sex))) = want else {
        return;
    };
    let mut pos = super::town::town_pos(selection.stage, &layouts);
    if let Some(h) = world.terrain_height_under(pos) {
        pos.y = h;
    }
    let serial = run.guid();
    hero::spawn_hero(
        &mut commands,
        &data::CLASSES[class],
        display,
        race,
        sex,
        serial,
        pos,
    );
}

pub(super) fn start_run(run: &mut Run, selection: &mut Selection) -> bool {
    let (Some(class), Some(&(_, race, sex))) = (
        selection.class_def(),
        selection.look.and_then(|i| selection.looks.get(i)),
    ) else {
        return false;
    };
    // The world goes to the battleground picked; until now it stood in the last one.
    // Local mod (VISION 8.18): every run starts in the one town, Goldshire.
    selection.stage = super::town::hub_stage();
    let next_guid = run.next_guid;
    *run = Run {
        class,
        race,
        sex,
        gold: 150,
        next_guid,
        area: AreaMode::Town,
        tier: 1,
        ..Run::default()
    };
    // Local mod: the class's first skill sits in the first skill slot; the rest drop.
    run.inv.skills[0] = Some(super::items::Item::skill(class.start, 1));
    // Local mod (VISION ch. 10): and a pack-clearer on key 2.
    if let Some(aoe) = super::balance::starter_aoe(class.start) {
        run.inv.skills[1] = Some(super::items::Item::skill(aoe, 1));
    }
    run.sync_abilities();
    run.hp = run.stats().max_hp;
    run.banner = Some((
        format!(
            "{} — Talk to Marcus or Arcanist Lyra (E), check Stash (E), or use the Map Device (E). H: controls",
            super::town_scene::town_name(selection.stage_def().name)
        ),
        5.5,
    ));
    run.version += 1;
    true
}

fn choices_for(run: &Run, rng: &mut Rng) -> Vec<Choice> {
    let mut pool: Vec<(Choice, f32)> = Vec::new();
    for (i, o) in run.abilities.iter().enumerate() {
        if o.level < data::MAX_ABILITY_LEVEL {
            pool.push((Choice::Upgrade(i), 1.2));
        }
    }
    if run.abilities.len() < data::MAX_ABILITIES {
        for key in run.class.pool {
            if !run.abilities.iter().any(|o| o.def.key == *key) {
                pool.push((Choice::NewAbility(data::ability(key)), 1.0));
            }
        }
    }
    for (i, (_, level)) in run.passives.iter().enumerate() {
        if *level < data::MAX_PASSIVE_LEVEL {
            pool.push((Choice::UpPassive(i), 0.8));
        }
    }
    if run.passives.len() < data::MAX_PASSIVES {
        for p in data::PASSIVES {
            if !run.passives.iter().any(|(q, _)| q.key == p.key) {
                pool.push((Choice::NewPassive(p), 0.5));
            }
        }
    }
    let mut out = Vec::with_capacity(3);
    while out.len() < 3 && !pool.is_empty() {
        let total: f32 = pool.iter().map(|(_, w)| w).sum();
        let mut pick = rng.f32() * total;
        let mut idx = pool.len() - 1;
        for (i, (_, w)) in pool.iter().enumerate() {
            if pick < *w {
                idx = i;
                break;
            }
            pick -= w;
        }
        out.push(pool.swap_remove(idx).0);
    }
    if out.is_empty() {
        out.push(Choice::Heal);
    }
    out
}

pub(super) fn roll_offer(run: Res<Run>, mut rng: ResMut<Rng>, mut offer: ResMut<Offer>) {
    offer.choices = choices_for(&run, &mut rng);
}

pub(super) fn pick(
    i: usize,
    run: &mut Run,
    offer: &mut Offer,
    rng: &mut Rng,
    next: &mut NextState<Phase>,
) {
    let Some(&choice) = offer.choices.get(i) else {
        return;
    };
    match choice {
        Choice::NewAbility(def) => run.abilities.push(Owned {
            def,
            level: 1,
            cd: 0.3,
        }),
        Choice::Upgrade(k) => run.abilities[k].level += 1,
        Choice::NewPassive(p) => run.passives.push((p, 1)),
        Choice::UpPassive(k) => run.passives[k].1 += 1,
        Choice::Heal => run.hp = run.stats().max_hp,
    }
    run.version += 1;
    run.pending_levels = run.pending_levels.saturating_sub(1);
    if run.pending_levels > 0 {
        offer.choices = choices_for(run, rng);
    } else {
        offer.choices.clear();
        next.set(Phase::Playing);
    }
}

pub(super) fn looks_for(
    class: &data::ClassDef,
    creatures: &crate::entities::Creatures,
) -> Vec<(u32, u8, u8)> {
    let mut out: Vec<(u32, u8, u8)> = Vec::new();
    for &d in class.looks {
        if let Some((race, sex)) = creatures.display_race_sex(d) {
            if !out.iter().any(|&(_, r, s)| r == race && s == sex) {
                out.push((d, race, sex));
            }
        }
    }
    out.sort_by_key(|&(_, r, s)| (r, s));
    out
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn buttons(
    mut commands: Commands,
    mut presses: Query<
        (&Interaction, &UiAction, &BaseColor, &mut BackgroundColor),
        Changed<Interaction>,
    >,
    mut next: ResMut<NextState<Phase>>,
    mut exit: MessageWriter<AppExit>,
    phase: Res<State<Phase>>,
    mut state: (
        ResMut<Run>,
        ResMut<Rng>,
        Res<Selection>,
        Res<super::layout::ZoneLayouts>,
        ResMut<super::town::MerchantStock>,
        ResMut<super::enemies::Spawner>,
        Res<super::town::NearbyInteractable>,
    ),
    world_q: (
        benilla_world::world_point::WorldPoint,
        benilla_world::collision::WorldCollision,
    ),
    mut hero_q: Query<(&mut Transform, &mut Hero, &mut crate::net::ObjectStore)>,
    clear_on_advance: Query<
        Entity,
        Or<(
            With<super::enemies::Enemy>,
            With<super::enemies::Dying>,
            With<super::enemies::Gem>,
            With<super::items::GroundItem>,
            With<super::town::ExitPortal>,
        )>,
    >,
) {
    let (
        ref mut run,
        ref mut rng,
        ref selection,
        ref layouts,
        ref mut merchant,
        ref mut spawner,
        ref nearby,
    ) = state;
    let (ref world, ref collision) = world_q;
    let stage = selection.stage.min(data::MAPS.len() - 1);
    for (interaction, action, base, mut bg) in &mut presses {
        match interaction {
            Interaction::Hovered => bg.0 = BUTTON_HOT,
            Interaction::None => bg.0 = base.0,
            Interaction::Pressed => {
                bg.0 = BUTTON_HOT;
                match (*action, *phase.get()) {
                    (UiAction::Resume, Phase::Paused) => next.set(Phase::Playing),
                    (UiAction::MainMenu, Phase::Paused | Phase::GameOver) => next.set(Phase::Menu),
                    (UiAction::Quit, Phase::Paused | Phase::GameOver) => {
                        exit.write(AppExit::Success);
                    }
                    (UiAction::NewCharacter, Phase::Paused) => {
                        super::save::erase(run.class.name);
                        next.set(Phase::Menu);
                    }
                    (UiAction::RespawnTown, Phase::GameOver) => {
                        // Local mod (VISION ch. 10): a death also costs XP towards the next level.
                        let xp_lost = super::balance::death_xp_loss(run.xp, run.level, run.tier);
                        run.xp -= xp_lost;
                        if let Ok((mut tf, mut hm, mut store)) = hero_q.single_mut() {
                            super::units::revive_unit(&mut store);
                            super::town::recall_to_town(
                                run, stage, layouts, &mut tf, &mut hm, world, collision,
                            );
                        }
                        // Local mod: softcore death costs a tenth of the gold carried.
                        let lost = run.gold / 10;
                        run.gold -= lost;
                        run.version += 1;
                        run.banner = Some((
                            format!(
                                "You died: -{lost} gold, -{:.0} XP. Gear and stash are safe.",
                                xp_lost
                            ),
                            4.0,
                        ));
                        next.set(Phase::Playing);
                    }
                    (UiAction::RecallTown, Phase::Playing)
                        if matches!(run.area, AreaMode::Road { .. }) =>
                    {
                        if let Ok((mut tf, mut hm, _)) = hero_q.single_mut() {
                            super::town::recall_to_town(
                                run, stage, layouts, &mut tf, &mut hm, world, collision,
                            );
                        }
                    }
                    (UiAction::Interact, Phase::Playing) => {
                        if let Some(target) = nearby.0.as_ref() {
                            if let Ok((mut tf, mut hm, _)) = hero_q.single_mut() {
                                let entities: Vec<Entity> = clear_on_advance.iter().collect();
                                super::town::activate_interactable(
                                    target.kind,
                                    &mut commands,
                                    run,
                                    rng,
                                    selection,
                                    layouts,
                                    merchant,
                                    spawner,
                                    &mut next,
                                    world,
                                    collision,
                                    &mut tf,
                                    &mut hm,
                                    &entities,
                                );
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

pub(super) fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    mut selection: ResMut<Selection>,
    mut run: ResMut<Run>,
    mut next: ResMut<NextState<Phase>>,
) {
    match phase.get() {
        Phase::Menu => {
            if keys.just_pressed(KeyCode::Enter) && start_run(&mut run, &mut selection) {
                next.set(Phase::Playing);
            }
        }
        Phase::Playing => {
            if keys.just_pressed(KeyCode::Escape) {
                next.set(Phase::Paused);
            }
        }
        Phase::Paused => {
            if keys.just_pressed(KeyCode::Escape) {
                next.set(Phase::Playing);
            }
        }
        Phase::LevelUp
        | Phase::Character
        | Phase::SkillTree
        | Phase::Admin
        | Phase::Merchant
        | Phase::GemVendor
        | Phase::Stash
        | Phase::Forge
        | Phase::Waypoint
        | Phase::WorldMap => {}
        Phase::GameOver => {
            if keys.just_pressed(KeyCode::Enter) {
                next.set(Phase::Menu);
            }
        }
    }
}

/// The class's looks once the creature data is in, defaulting to the first. The auto-runner picks
/// a class with no look; the menu itself always sets both.
pub(super) fn refresh_menu(
    mut selection: ResMut<Selection>,
    creatures: Option<Res<crate::entities::Creatures>>,
) {
    if let (Some(class), Some(creatures)) = (selection.class_def(), creatures.as_deref()) {
        if selection.looks.is_empty() {
            let looks = looks_for(class, creatures);
            if !looks.is_empty() {
                selection.looks = looks;
                selection.look = Some(0);
                selection.version += 1;
            }
        }
    }
}

/// What a level-up card shows.
pub(super) struct CardText {
    pub spell: u32,
    pub name: String,
    pub tag: String,
    pub tag_color: Color,
    pub desc: String,
    /// `(rank now, top rank)`, for the pips; `None` for the healthstone.
    pub ranks: Option<(u8, u8)>,
}

pub(super) fn describe_card(
    choice: Choice,
    run: &Run,
    spells: Option<&crate::ui_action::Spells>,
) -> CardText {
    let new = Color::srgb(0.3, 1.0, 0.3);
    match choice {
        Choice::NewAbility(def) => {
            let stats = run.stats();
            let c = cast_at(def, 1, &stats);
            CardText {
                spell: def.spell,
                name: spell_name(spells, def.spell, def.key),
                tag: "New spell".into(),
                tag_color: new,
                desc: format!("{}.", ability_body(def, &c)),
                ranks: Some((0, data::MAX_ABILITY_LEVEL)),
            }
        }
        Choice::Upgrade(k) => {
            let o = &run.abilities[k];
            let next = o.level + 1;
            let stats = run.stats();
            let (a, b) = (
                cast_at(o.def, o.level, &stats),
                cast_at(o.def, next, &stats),
            );
            // What actually changes, as before → after.
            let mut lines = Vec::new();
            let (da, db) = if a.dmg > 0.0 {
                (a.dmg, b.dmg)
            } else {
                (a.dot, b.dot)
            };
            if db > da {
                lines.push(format!("Damage {} » {}", num(da), num(db)));
            }
            if b.cooldown < a.cooldown - 0.01 {
                lines.push(format!(
                    "Cooldown {}s » {}s",
                    num(a.cooldown),
                    num(b.cooldown)
                ));
            }
            if b.count > a.count {
                lines.push(format!("Targets {} » {}", a.count, b.count));
            }
            if b.radius > a.radius + 0.05 {
                lines.push(format!("Area {} » {} yd", num(a.radius), num(b.radius)));
            }
            if b.duration > a.duration + 0.05 {
                lines.push(format!("Lasts {}s » {}s", num(a.duration), num(b.duration)));
            }
            CardText {
                spell: o.def.spell,
                name: spell_name(spells, o.def.spell, o.def.key),
                tag: format!("Rank {} » {next}", o.level),
                tag_color: Color::WHITE,
                desc: lines.join("\n"),
                ranks: Some((o.level, data::MAX_ABILITY_LEVEL)),
            }
        }
        Choice::NewPassive(p) => CardText {
            spell: p.spell,
            name: p.name.into(),
            tag: "New talent".into(),
            tag_color: new,
            desc: passive_text(p.stat, p.per_level),
            ranks: Some((0, data::MAX_PASSIVE_LEVEL)),
        },
        Choice::UpPassive(k) => {
            let (p, level) = run.passives[k];
            let fmt = |v: f32| match p.stat {
                Stat::Regen | Stat::Armor => num(v),
                _ => pct(v),
            };
            CardText {
                spell: p.spell,
                name: p.name.into(),
                tag: format!("Rank {level} » {}", level + 1),
                tag_color: Color::WHITE,
                desc: format!(
                    "{}\n{} » {}",
                    stat_label(p.stat),
                    fmt(p.per_level * f32::from(level)),
                    fmt(p.per_level * f32::from(level + 1)),
                ),
                ranks: Some((level, data::MAX_PASSIVE_LEVEL)),
            }
        }
        Choice::Heal => CardText {
            spell: 5720,
            name: "Healthstone".into(),
            tag: "Restore".into(),
            tag_color: Color::WHITE,
            desc: "Everything is mastered. Restores all health.".into(),
            ranks: None,
        },
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn refresh_hud(
    mut commands: Commands,
    time: Res<Time>,
    phase: Res<State<Phase>>,
    mut run: ResMut<Run>,
    selection: Res<Selection>,
    font: Res<HudFont>,
    nearby: Res<super::town::NearbyInteractable>,
    spawner: Res<super::enemies::Spawner>,
    hero: Query<&Transform, With<Hero>>,
    enemies: Query<&super::enemies::Enemy>,
    mut texts: ParamSet<(
        Query<&mut Text, With<LevelText>>,
        Query<&mut Text, With<TimerText>>,
        Query<&mut Text, With<KillText>>,
        Query<&mut Text, With<BannerText>>,
        Query<&mut Text, With<OverTitle>>,
        Query<&mut Text, With<OverStats>>,
        Query<&mut Text, With<XpText>>,
        Query<&mut Text, With<InteractPromptText>>,
    )>,
    mut ui_vis: ParamSet<(
        Query<&mut Node, With<XpFill>>,
        Query<(&mut Node, &mut Visibility), With<InteractPrompt>>,
        Query<(&mut Node, &mut Visibility), With<TownBtn>>,
    )>,
    rows: Query<(Entity, Has<AbilityRow>), Or<(With<AbilityRow>, With<PassiveRow>)>>,
    mut sweeps: ResMut<Assets<SweepUiMaterial>>,
    mut last_version: Local<Option<u32>>,
    mut header_spans: Query<(&mut TextSpan, &mut TextColor, &HeaderPart)>,
) {
    let need = data::xp_to_next(run.level);
    if let Ok(mut n) = ui_vis.p0().single_mut() {
        n.width = Val::Percent((run.xp / need * 100.0).clamp(0.0, 100.0));
    }
    if let Ok(mut t) = texts.p6().single_mut() {
        let xp = format!("XP {} / {}", run.xp as u32, need as u32);
        if **t != xp {
            **t = xp;
        }
    }
    if let Ok(mut t) = texts.p0().single_mut() {
        **t = format!("Level {}", run.level);
    }
    let alive = enemies.iter().filter(|e| !e.dead).count();
    let header = match run.area {
        AreaMode::Town => HeaderParts {
            title: super::town_scene::town_name(selection.stage_def().name).to_string(),
            tier: "  ·  Town".into(),
            town: true,
            ..default()
        },
        AreaMode::Road { tier } => {
            let cleared = spawner.packs.iter().filter(|p| p.cleared).count();
            let total = spawner.packs.len().max(1);
            let boss_str = hero.single().ok().map_or_else(
                || format!("Foes {alive}"),
                |htf| {
                    let d = super::units::flat(spawner.boss_pos - htf.translation);
                    let dist = d.length().round() as u32;
                    let ang = (-d.z).atan2(d.x).to_degrees();
                    let dir = match ((ang + 22.5 + 360.0) % 360.0 / 45.0) as u32 {
                        0 => "E",
                        1 => "NE",
                        2 => "N",
                        3 => "NW",
                        4 => "W",
                        5 => "SW",
                        6 => "S",
                        _ => "SE",
                    };
                    format!("Boss {dist} yd {dir}")
                },
            );
            // Local mod: the map's modifiers (a corruption included), if any.
            let mods: Vec<&str> = super::enemies::map_mods(&run)
                .into_iter()
                .map(|k| super::enemies::TIER_MODS[k].0)
                .collect();
            // Local mod (VISION ch. 10): the map's level, and the XP cut when out-levelled.
            let status = if run.road_boss_slain {
                "Boss slain! The exit portal is open.".to_string()
            } else {
                format!(
                    "{}  ·  Packs {cleared}/{total}  ·  {boss_str}",
                    super::balance::level_note(run.level, tier)
                )
            };
            HeaderParts {
                title: selection.stage_def().name.to_string(),
                tier: format!("  ·  T{tier}"),
                town: false,
                mods: mods.join(" · "),
                status,
                won: run.road_boss_slain,
                objective: super::objectives::status_text(&run),
            }
        }
    };
    if let Ok(mut t) = texts.p1().single_mut() {
        if **t != header.title {
            **t = header.title.clone();
        }
    }
    for (mut span, mut color, part) in &mut header_spans {
        let (text, c) = header_span(&header, *part);
        if **span != text {
            **span = text;
        }
        if color.0 != c {
            color.0 = c;
        }
    }
    let (kills, gold) = (run.kills, run.gold);
    if let Ok(mut t) = texts.p2().single_mut() {
        **t = format!("Kills {kills}    Gold {gold}");
    }
    let show_prompt = *phase.get() == Phase::Playing && nearby.0.is_some();
    if let Some(target) = nearby.0.as_ref() {
        if let Ok(mut t) = texts.p7().single_mut() {
            if **t != target.prompt {
                **t = target.prompt.clone();
            }
        }
    }
    if let Ok((mut node, mut vis)) = ui_vis.p1().single_mut() {
        let want_d = if show_prompt { Display::Flex } else { Display::None };
        let want_v = if show_prompt { Visibility::Inherited } else { Visibility::Hidden };
        if node.display != want_d {
            node.display = want_d;
        }
        if *vis != want_v {
            *vis = want_v;
        }
    }
    let show_town = *phase.get() == Phase::Playing
        && matches!(run.area, AreaMode::Road { .. })
        && run.dead_t.is_none();
    if let Ok((mut node, mut vis)) = ui_vis.p2().single_mut() {
        let want_d = if show_town { Display::Flex } else { Display::None };
        let want_v = if show_town { Visibility::Inherited } else { Visibility::Hidden };
        if node.display != want_d {
            node.display = want_d;
        }
        if *vis != want_v {
            *vis = want_v;
        }
    }
    let banner = match run.banner.as_mut() {
        Some((msg, t)) => {
            *t -= time.delta_secs();
            if *t > 0.0 {
                msg.clone()
            } else {
                String::new()
            }
        }
        None => String::new(),
    };
    if banner.is_empty() {
        run.banner = None;
    }
    // Modal screens own the centre of the window (and draw their own footer banner).
    let banner = if *phase.get() != Phase::Playing {
        String::new()
    } else {
        banner
    };
    if let Ok(mut t) = texts.p3().single_mut() {
        if **t != banner {
            **t = banner;
        }
    }
    let title = if run.won {
        "Victory!"
    } else {
        "You have fallen"
    }
    .to_string();
    if let Ok(mut t) = texts.p4().single_mut() {
        **t = title;
    }
    // Local mod (VISION 8.24): a death names its killer and how to avoid it next time.
    let summary = match (run.won, super::hero::death_recap(&run)) {
        (false, Some(recap)) => recap,
        _ => format!(
            "{} {} in {}   —   press Enter to play again",
            crate::char_select::race_name(run.race),
            run.class.name,
            selection.map_def().name,
        ),
    };
    if let Ok(mut t) = texts.p5().single_mut() {
        if **t != summary {
            **t = summary;
        }
    }

    // The ability and passive icons, rebuilt when the build changes.
    if *last_version == Some(run.version) {
        return;
    }
    *last_version = Some(run.version);
    let f = &font.0;
    for (row, is_abilities) in &rows {
        commands.entity(row).despawn_related::<Children>();
        commands.entity(row).with_children(|row| {
            let entries: Vec<(u32, u8, f32, TipFor)> = if is_abilities {
                run.abilities
                    .iter()
                    .enumerate()
                    .map(|(i, o)| (o.def.spell, o.level, 40.0, TipFor::Ability(i)))
                    .collect()
            } else {
                run.passives
                    .iter()
                    .enumerate()
                    .map(|(i, (p, l))| (p.spell, *l, 30.0, TipFor::Passive(i)))
                    .collect()
            };
            for (spell, level, size, tip) in entries {
                let ability = match &tip {
                    TipFor::Ability(i) => Some(*i),
                    _ => None,
                };
                row.spawn((
                    Node {
                        width: Val::Px(size),
                        height: Val::Px(size),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(EDGE),
                    Interaction::default(),
                    tip,
                ))
                .with_children(|slot| {
                    slot.spawn(icon(spell, size - 2.0));
                    // The cooldown sweep sits over the icon, under the level text.
                    if let Some(i) = ability {
                        let handle = sweeps.add(SweepUiMaterial { sweep: 0.0 });
                        slot.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            MaterialNode(handle.clone()),
                            AbilitySweep { handle, index: i },
                        ));
                    }
                    slot.spawn(Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(2.0),
                        bottom: Val::Px(0.0),
                        ..default()
                    })
                    .with_children(|n| {
                        n.spawn(text(f, level.to_string(), 12.0, Color::WHITE));
                    });
                    // Local mod (VISION 8.1): the slot's key, and its red "nothing in reach" flash.
                    if let Some(i) = ability {
                        let key_slot = super::combat::slot_of(&run, i).unwrap_or(i);
                        let glyph = super::combat::slot_glyph(&run, key_slot);
                        slot.spawn(Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(2.0),
                            top: Val::Px(0.0),
                            ..default()
                        })
                        .with_children(|n| {
                            n.spawn(text(f, glyph, 12.0, Color::srgb(1.0, 0.84, 0.2)));
                        });
                        slot.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            super::combat::SlotFlash(key_slot),
                        ));
                    }
                });
            }
        });
    }
}

/// Fill icon slots from `SpellIcon.dbc` once the client data and the asset reader are up.
pub(super) fn fill_icons(
    mut commands: Commands,
    mut slots: Query<(Entity, &mut ImageNode, &SpellIcon), Without<IconDone>>,
    spells: Option<Res<crate::ui_action::Spells>>,
    mut assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
    mut cache: Local<HashMap<u32, Handle<Image>>>,
) {
    let (Some(spells), Some(assets)) = (spells.as_deref(), assets.as_deref_mut()) else {
        return;
    };
    for (e, mut img, icon) in &mut slots {
        let handle = match cache.get(&icon.0) {
            Some(h) => Some(h.clone()),
            None => {
                let path = spells
                    .catalog
                    .get(icon.0)
                    .and_then(|d| d.icon.clone())
                    .unwrap_or_else(|| "Interface\\Icons\\INV_Misc_QuestionMark".into());
                let h = assets.sprite_texture(&format!("{path}.blp"), &mut images);
                if let Some(h) = &h {
                    cache.insert(icon.0, h.clone());
                }
                h
            }
        };
        if let Some(h) = handle {
            img.image = h;
            img.color = Color::WHITE;
        }
        commands.entity(e).insert(IconDone);
    }
}

/// The mobility button: shown once learned, its icon the class's spell, its sweep the cooldown.
#[allow(clippy::type_complexity)]
pub(super) fn refresh_mobility(
    run: Res<Run>,
    mut commands: Commands,
    mut slot: Query<&mut Node, With<MobilitySlot>>,
    icon: Query<(Entity, Option<&SpellIcon>), With<MobilityIcon>>,
    sweep: Query<&MobilitySweep>,
    mut mats: ResMut<Assets<SweepUiMaterial>>,
) {
    let def = run.mobility();
    if let Ok(mut node) = slot.single_mut() {
        let display = if def.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    let Some(def) = def else { return };
    // A new spell re-arms the icon fill ([`fill_icons`]).
    if let Ok((e, have)) = icon.single() {
        if have.is_none_or(|s| s.0 != def.spell) {
            commands
                .entity(e)
                .remove::<IconDone>()
                .insert(SpellIcon(def.spell));
        }
    }
    if let Ok(s) = sweep.single() {
        let f = (run.mobile.cd / def.cooldown.max(0.01)).clamp(0.0, 1.0);
        if let Some(m) = mats.get_mut(&s.0) {
            if m.sweep != f {
                m.sweep = f;
            }
        }
    }
}

/// Drive each ability icon's cooldown sweep from its remaining cooldown.
pub(super) fn update_cooldown_sweeps(
    run: Res<Run>,
    mut mats: ResMut<Assets<SweepUiMaterial>>,
    sweeps: Query<&AbilitySweep>,
) {
    let stats = run.stats();
    for s in &sweeps {
        let Some(o) = run.abilities.get(s.index) else {
            continue;
        };
        let total = o.cooldown(&stats).max(0.01);
        let f = (o.cd / total).clamp(0.0, 1.0);
        if let Some(m) = mats.get_mut(&s.handle) {
            m.sweep = f;
        }
    }
}

/// Draw each [`UiArt`] region once its file can be read.
pub(super) fn fill_art(
    mut commands: Commands,
    mut regions: Query<(Entity, &mut ImageNode, &UiArt), Without<ArtDone>>,
    assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut assets) = assets else { return };
    for (e, mut img, art) in &mut regions {
        commands.entity(e).insert(ArtDone);
        let Some(h) = assets.sprite_texture(art.path, &mut images) else {
            warn!("survivors: no UI art {}", art.path);
            continue;
        };
        let [l, r, t, b] = art.coords;
        if let Some(size) = images.get(&h).map(Image::size_f32) {
            img.rect = Some(Rect::new(l * size.x, t * size.y, r * size.x, b * size.y));
        }
        img.image = h;
        img.color = art.tint;
    }
}

/// The reference lays its UI out on a screen 768 units tall at any resolution (`useUiScale` off).
pub(super) fn apply_ui_scale(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut scale: ResMut<UiScale>,
) {
    let Ok(window) = windows.single() else { return };
    let want = window.height() / 768.0;
    if want > 0.0 && (scale.0 - want).abs() > 1e-4 {
        scale.0 = want;
    }
}

/// Between the hero's feet and the top of its plate's bar, in gx units.
const PLATE_FEET_GAP: f32 = 0.004;
/// A couple of screen pixels lower than the gap alone sets it.
const PLATE_NUDGE: f32 = 2.0;

/// The hero's nameplate under its feet, sized from the screen diagonal as [`crate::vplates`]
/// sizes a plate, outside the UI scale. The border's top half seats a name the hero has none of,
/// so the plate rises until its bar sits just under the feet.
#[allow(clippy::type_complexity)]
pub(super) fn hero_plate(
    run: Res<Run>,
    ui_scale: Res<UiScale>,
    hero: Query<&Transform, With<Hero>>,
    cams: Query<(&Camera, &Transform), With<WorldCamera>>,
    mut nodes: ParamSet<(
        Query<(&mut Node, &mut Visibility), With<HpFrame>>,
        Query<&mut Node, With<HpBar>>,
        Query<&mut Node, With<HpFill>>,
        Query<&mut Node, With<ShieldFill>>,
        Query<&mut Node, With<HpLevelSeat>>,
    )>,
    mut level: Query<(&mut Text, &mut TextFont), With<HpLevel>>,
) {
    use crate::vplates::{
        gx_px, plate_basis, text_px, BAR_H, BAR_OFF_X, BAR_OFF_Y, BAR_W, LEVEL_H, LEVEL_OFF_X,
        LEVEL_OFF_Y, PLATE_H, PLATE_W,
    };
    let seat = hero.single().ok().and_then(|h| {
        let (cam, tf) = cams.single().ok()?;
        let viewport = cam.logical_viewport_size()?;
        let feet = cam
            .world_to_viewport(&GlobalTransform::from(*tf), h.translation)
            .ok()?;
        Some((feet, viewport))
    });
    let mut frames = nodes.p0();
    let Ok((mut frame, mut vis)) = frames.single_mut() else {
        return;
    };
    let Some((feet, viewport)) = seat else {
        *vis = Visibility::Hidden;
        return;
    };
    *vis = Visibility::Inherited;
    let s = ui_scale.0;
    let basis = plate_basis(viewport);
    let gx = |v: f32| gx_px(v, basis) / s;
    let (pw, ph) = (gx(PLATE_W), gx(PLATE_H));
    let bar_top = ph - gx(BAR_OFF_Y) - gx(BAR_H);
    frame.width = Val::Px(pw);
    frame.height = Val::Px(ph);
    frame.left = Val::Px(feet.x / s - pw / 2.0);
    frame.top = Val::Px(feet.y / s + gx(PLATE_FEET_GAP) - bar_top + PLATE_NUDGE / s);
    if let Ok(mut bar) = nodes.p1().single_mut() {
        bar.left = Val::Px(gx(BAR_OFF_X));
        bar.top = Val::Px(bar_top);
        bar.width = Val::Px(gx(BAR_W));
        bar.height = Val::Px(gx(BAR_H));
    }
    let stats = run.stats();
    let hp = (run.hp / stats.max_hp).clamp(0.0, 1.0);
    let shield = if run.shield_t > 0.0 {
        (run.shield / stats.max_hp).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if let Ok(mut n) = nodes.p2().single_mut() {
        n.width = Val::Percent(hp * 100.0);
    }
    if let Ok(mut n) = nodes.p3().single_mut() {
        n.width = Val::Percent(shield * 100.0);
    }
    if let Ok(mut seat) = nodes.p4().single_mut() {
        seat.left = Val::Px(pw - gx(LEVEL_OFF_X));
        seat.top = Val::Px(ph - gx(LEVEL_OFF_Y));
    }
    if let Ok((mut text, mut font)) = level.single_mut() {
        let n = run.level.to_string();
        if text.0 != n {
            text.0 = n;
        }
        let size = text_px(LEVEL_H, basis) / s;
        if font.font_size != size {
            font.font_size = size;
        }
    }
}

/// `MainMenuExpBar`'s `OnEnter` and `OnLeave`: the numbers show while the cursor is on the bar.
pub(super) fn xp_hover(
    bars: Query<&Interaction, (With<XpBar>, Changed<Interaction>)>,
    mut texts: Query<&mut Visibility, With<XpText>>,
) {
    for interaction in &bars {
        let want = if *interaction == Interaction::None {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        for mut v in &mut texts {
            *v = want;
        }
    }
}

// ── The build icons' `GameTooltip` ──────────────────────────────────────────────────────────────

/// `TOOLTIP_DEFAULT_BACKGROUND_COLOR`, the `GameTooltip` backdrop tint (`GameTooltip.lua`).
const TIP_FILL: Color = Color::srgb(0.09, 0.09, 0.19);
/// The grey a spell tooltip prints its rank in, right of the name.
const TIP_GREY: Color = Color::srgb(0.5, 0.5, 0.5);

/// One tooltip line: the left text, an optional right-aligned one, the colour and font size
/// (`GameTooltipHeaderText` 14, `GameTooltipText` 12).
struct TipLine {
    left: String,
    right: Option<(String, Color)>,
    color: Color,
    size: f32,
}

impl TipLine {
    fn new(left: impl Into<String>, color: Color) -> Self {
        Self {
            left: left.into(),
            right: None,
            color,
            size: 12.0,
        }
    }

    fn right(mut self, text: impl Into<String>, color: Color) -> Self {
        self.right = Some((text.into(), color));
        self
    }

    fn header(mut self) -> Self {
        self.size = 14.0;
        self
    }
}

/// A number as the tooltips print it: whole when near enough, else to one decimal.

/// The results screen's tiles and its line under the title.
#[allow(clippy::type_complexity)]
pub(super) fn refresh_results(
    run: Res<Run>,
    selection: Res<Selection>,
    mut over_texts: ParamSet<(
        Query<(&OverStat, &mut Text)>,
        Query<&mut Text, With<OverLine>>,
    )>,
) {
    let secs = run.elapsed as u32;
    let stats_line = if run.won {
        selection.map_def().victory
    } else {
        "The horde was too much this time."
    };
    let values = [
        format!("{:02}:{:02}", secs / 60, secs % 60),
        run.level.to_string(),
        run.kills.to_string(),
        compact(run.damage_done),
        run.bosses.to_string(),
    ];
    for (stat, mut t) in &mut over_texts.p0() {
        if let Some(v) = values.get(stat.0) {
            if **t != *v {
                **t = v.clone();
            }
        }
    }
    if let Ok(mut t) = over_texts.p1().single_mut() {
        if **t != stats_line {
            **t = stats_line.to_string();
        }
    }
}

/// 12.3k, 4.5M.
fn compact(v: f64) -> String {
    if v >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if v >= 1e4 {
        format!("{:.1}k", v / 1e3)
    } else {
        format!("{}", v.round() as u64)
    }
}

fn num(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

fn pct(v: f32) -> String {
    format!("{}%", num(v * 100.0))
}

/// The numbers an ability casts with at a level, as [`super::abilities::cast_abilities`] takes
/// them from [`Owned`].
struct Cast {
    dmg: f32,
    dot: f32,
    count: u32,
    radius: f32,
    duration: f32,
    cooldown: f32,
}

fn cast_at(def: &'static AbilityDef, level: u8, stats: &Stats) -> Cast {
    let o = Owned {
        def,
        level,
        cd: 0.0,
    };
    let profile = super::gems::ability_profile(def);
    let flat_bonus = stats.damage * (0.35 + 0.08 * def.cooldown);
    let mult = stats.might * stats.school_amp(profile.school);
    Cast {
        dmg: (def.damage * o.damage_mult() + flat_bonus) * mult,
        dot: def.dot * o.damage_mult() * mult,
        count: o.count(),
        radius: o.radius(stats),
        duration: o.duration(),
        cooldown: o.cooldown(stats),
    }
}

fn effect_text(effect: Effect) -> Option<String> {
    Some(match effect {
        Effect::None => return None,
        Effect::Slow(m, t) => format!("slowing them by {} for {} sec", pct(1.0 - m), num(t)),
        Effect::Root(t) => format!("freezing them in place for {} sec", num(t)),
        Effect::Stun(t) => format!("stunning them for {} sec", num(t)),
        Effect::Fear(t) => format!("sending them fleeing for {} sec", num(t)),
        Effect::Weaken(m, t) => format!(
            "cutting their damage by {} for {} sec",
            pct(1.0 - m),
            num(t)
        ),
        Effect::Drain(f) => format!("healing you for {} of the damage", pct(f)),
        Effect::Execute(f) => format!("killing them outright below {} health", pct(f)),
    })
}

/// What an ability does at these numbers, in the voice of a spell description.
fn ability_body(def: &AbilityDef, c: &Cast) -> String {
    let d = num(c.dmg);
    let burst = def.duration <= 0.0;
    let mut s = match def.kind {
        Kind::Bolt | Kind::Strike | Kind::Melee => {
            let toughest = matches!(def.key, "pyroblast" | "aimed_shot" | "exorcism" | "starfire");
            let melee = def.kind == Kind::Melee;
            let who = match (toughest, melee, c.count) {
                (true, _, 1) => "the toughest enemy in range".to_string(),
                (true, _, n) => format!("the {n} toughest enemies in range"),
                (false, true, 1) => "the closest enemy".into(),
                (false, true, n) => format!("the {n} closest enemies"),
                (false, false, 1) => "the nearest enemy".into(),
                (false, false, n) => format!("the {n} nearest enemies"),
            };
            let mut s = format!("{} {who} for {d} damage", if melee { "Strikes" } else { "Hits" });
            if c.radius > 0.0 && !melee {
                s += &format!(", and everything within {} yd of the hit", num(c.radius));
            }
            s
        }
        Kind::Nova => format!("Deals {d} damage to every enemy within {} yd of you", num(c.radius)),
        Kind::Cone => format!("Deals {d} damage to every enemy in a {} yd cone toward the closest", num(c.radius)),
        Kind::Ground | Kind::GroundSelf => {
            let at = if def.kind == Kind::GroundSelf { "around you" } else { "on the thickest pack" };
            if burst {
                format!("Strikes a {} yd area {at} for {d} damage", num(c.radius))
            } else {
                format!(
                    "Covers a {} yd area {at} for {} sec, dealing {d} damage every second",
                    num(c.radius),
                    num(c.duration)
                )
            }
        }
        Kind::Chain => format!(
            "Strikes the nearest enemy for {d} damage, then jumps to {} more within {} yd of each other, 15% weaker with every jump",
            c.count,
            num(c.radius)
        ),
        Kind::Dot => format!(
            "Afflicts {} enemies in range with {} damage every second for {} sec",
            c.count,
            num(c.dot),
            num(c.duration)
        ),
        Kind::Aura => format!(
            "Every {} sec, deals {d} damage to every enemy within {} yd of you",
            num(c.cooldown),
            num(c.radius)
        ),
        Kind::Orbit => format!(
            "Every {} sec, zaps {} within {} yd of you for {d} damage",
            num(c.cooldown),
            if c.count == 1 { "an enemy".to_string() } else { format!("{} enemies", c.count) },
            num(c.radius)
        ),
        Kind::Shield => format!("Absorbs the next {d} damage you take within {} sec", num(c.duration)),
        Kind::Immune => format!(
            "When an enemy closes in, makes you immune to all damage for {} sec",
            num(c.duration)
        ),
        Kind::Thorns => format!(
            "When enemies close in, deals {d} damage to every attacker for {} sec",
            num(c.duration)
        ),
        Kind::Heal => format!("Below 85% health, heals you for {d} over {} sec", num(c.duration)),
        Kind::Totem if def.key == "magma_totem" => format!(
            "Drops a totem for {} sec that burns every enemy within {} yd for {d} damage every 2 sec",
            num(c.duration),
            num(c.radius)
        ),
        Kind::Totem => format!(
            "Drops a totem for {} sec that hits the nearest enemy within {} yd for {d} damage every second",
            num(c.duration),
            num(def.range)
        ),
    };
    // Areas that tick carry no over-time part; a burst leaves a 5 second one.
    let ground = matches!(def.kind, Kind::Ground | Kind::GroundSelf);
    if c.dot > 0.0 && def.kind != Kind::Dot && (!ground || burst) {
        let secs = if ground { 5.0 } else { c.duration };
        s += &format!(
            ", then {} damage every second for {} sec",
            num(c.dot),
            num(secs)
        );
    }
    if let Some(e) = effect_text(def.effect) {
        s += ", ";
        s += &e;
    }
    s.push('.');
    s
}

/// What the next rank changes, at the current stats.
fn next_rank(def: &AbilityDef, now: &Cast, next: &Cast) -> String {
    let what = match def.kind {
        Kind::Shield => "absorbed",
        Kind::Heal => "healing",
        _ => "damage",
    };
    let mut gains = Vec::new();
    if next.dmg > 0.0 && def.kind != Kind::Dot && def.kind != Kind::Immune {
        gains.push(format!("{} {what}", num(next.dmg)));
    }
    if next.dot > 0.0 {
        gains.push(format!("{} damage per second", num(next.dot)));
    }
    if next.count != now.count
        && matches!(
            def.kind,
            Kind::Bolt | Kind::Strike | Kind::Melee | Kind::Dot | Kind::Chain | Kind::Orbit
        )
    {
        gains.push(match def.kind {
            Kind::Chain => format!("{} jumps", next.count),
            _ => format!("{} targets", next.count),
        });
    }
    if next.radius > 0.0 {
        gains.push(format!("{} yd", num(next.radius)));
    }
    if next.duration > 0.0 {
        gains.push(format!("{} sec", num(next.duration)));
    }
    gains.push(format!("{} sec cooldown", num(next.cooldown)));
    gains.join(", ")
}

fn ability_tip(
    o: &Owned,
    stats: &Stats,
    spells: Option<&crate::ui_action::Spells>,
) -> Vec<TipLine> {
    let def = o.def;
    let now = cast_at(def, o.level, stats);
    let mut lines = vec![
        TipLine::new(spell_name(spells, def.spell, def.key), Color::WHITE)
            .header()
            .right(format!("Rank {}", o.level), TIP_GREY),
    ];
    let range = match def.kind {
        Kind::Melee => Some("Melee Range".to_string()),
        Kind::Bolt | Kind::Strike | Kind::Chain | Kind::Dot | Kind::Ground | Kind::Totem => {
            Some(format!("{} yd range", num(def.range)))
        }
        _ => None,
    };
    let mut cast = TipLine::new("Casts itself", Color::WHITE);
    if let Some(range) = range {
        cast = cast.right(range, Color::WHITE);
    }
    lines.push(cast);
    lines.push(
        TipLine::new("Instant", Color::WHITE)
            .right(format!("{} sec cooldown", num(now.cooldown)), Color::WHITE),
    );
    lines.push(TipLine::new(ability_body(def, &now), GOLD));
    if !matches!(
        def.kind,
        Kind::Shield | Kind::Immune | Kind::Heal | Kind::Dot
    ) {
        lines.push(TipLine::new(
            format!(
                "{} chance to critically strike for double damage",
                pct(stats.crit)
            ),
            DIM,
        ));
    }
    if o.level < data::MAX_ABILITY_LEVEL {
        let next = cast_at(def, o.level + 1, stats);
        lines.push(TipLine::new("Next rank:", Color::WHITE));
        lines.push(TipLine::new(next_rank(def, &now, &next), GOLD));
    } else {
        lines.push(TipLine::new("Highest rank", DIM));
    }
    lines
}

/// What a passive's bonus `v` does, in the voice of a buff.
/// A stat's short name, for the card's before » after line.
fn stat_label(stat: Stat) -> &'static str {
    match stat {
        Stat::Might => "All damage",
        Stat::MaxHp => "Maximum health",
        Stat::Speed => "Movement speed",
        Stat::Regen => "Health per second",
        Stat::Haste => "Recharge speed",
        Stat::Area => "Area size",
        Stat::Magnet => "Pickup range",
        Stat::Growth => "Experience gained",
        Stat::Armor => "Damage blocked per hit",
        Stat::Crit => "Critical strike chance",
        Stat::Strength => "Strength",
        Stat::Agility => "Agility",
        Stat::Intelligence => "Intelligence",
        Stat::Damage => "Flat Damage",
        Stat::Reach => "Attack reach",
        Stat::SpellAmp => "Spell amplifier",
        Stat::CritMult => "Crit multiplier",
        Stat::DoubleHit => "Extra attack chance",
        Stat::FireAmp => "Fire damage",
        Stat::FrostAmp => "Frost damage",
        Stat::ShadowAmp => "Shadow damage",
        Stat::HolyAmp => "Holy damage",
        Stat::NatureAmp => "Nature damage",
        Stat::PhysAmp => "Physical damage",
        Stat::LifeLeech => "Life leech",
        Stat::LifeOnKill => "Life on kill",
        Stat::Thorns => "Thorns",
        Stat::Dodge => "Dodge chance",
        Stat::Fortify => "Damage taken",
        Stat::MagicFind => "Magic find",
        Stat::GoldFind => "Gold find",
        Stat::SkillLevels => "Skill levels",
        Stat::Projectiles => "Projectiles",
        Stat::BossDamage => "Boss damage",
    }
}

fn passive_text(stat: Stat, v: f32) -> String {
    match stat {
        Stat::Might => format!("Increases all damage you deal by {}.", pct(v)),
        Stat::MaxHp => format!("Increases your maximum health by {}.", pct(v)),
        Stat::Speed => format!("Increases your movement speed by {}.", pct(v)),
        Stat::Regen => format!("Restores {} health every second.", num(v)),
        Stat::Haste => format!("Your abilities recharge {} faster.", pct(v)),
        Stat::Area => format!("Increases the size of your areas of effect by {}.", pct(v)),
        Stat::Magnet => format!("Increases your pickup range by {}.", pct(v)),
        Stat::Growth => format!("Increases the experience you gain by {}.", pct(v)),
        Stat::Armor => format!("Reduces the damage of every hit you take by {}.", num(v)),
        Stat::Crit => format!(
            "Increases your chance to critically strike for bonus damage by {}.",
            pct(v)
        ),
        Stat::Strength => format!("Increases Strength by {} (HP, Armor, Physical Damage).", num(v)),
        Stat::Agility => format!("Increases Agility by {} (Haste, Crit, Move Speed).", num(v)),
        Stat::Intelligence => format!("Increases Intelligence by {} (Spell Amp, Elemental Amps, XP).", num(v)),
        Stat::Damage => format!("Adds {} flat base damage to your abilities.", num(v)),
        Stat::Reach => format!("Increases melee & cast reach by {}.", pct(v)),
        Stat::SpellAmp => format!("Amplifies spell damage by {}.", pct(v)),
        Stat::CritMult => format!("Increases critical strike damage multiplier by {}.", pct(v)),
        Stat::DoubleHit => format!("Grants {} chance to strike an extra time.", pct(v)),
        Stat::FireAmp => format!("Increases Fire damage by {}.", pct(v)),
        Stat::FrostAmp => format!("Increases Frost damage by {}.", pct(v)),
        Stat::ShadowAmp => format!("Increases Shadow damage by {}.", pct(v)),
        Stat::HolyAmp => format!("Increases Holy damage by {}.", pct(v)),
        Stat::NatureAmp => format!("Increases Nature damage by {}.", pct(v)),
        Stat::PhysAmp => format!("Increases Physical damage by {}.", pct(v)),
        other => format!("{}.", super::items::mod_text(other, v)),
    }
}

/// The hero's total for the stat a passive raises, every source counted.
pub(super) fn stat_total(stat: Stat, s: &Stats) -> String {
    match stat {
        Stat::Might => format!("Damage dealt: {}", pct(s.might)),
        Stat::MaxHp => format!("Maximum health: {}", num(s.max_hp)),
        Stat::Speed => format!("Movement speed: {} yd/s", num(s.speed)),
        Stat::Regen => format!("Health restored: {}/sec", num(s.regen)),
        Stat::Haste => format!("Cooldowns: {} shorter", pct(s.haste.min(0.75))),
        Stat::Area => format!("Area of effect: {}", pct(s.area)),
        Stat::Magnet => format!("Pickup range: {} yd", num(s.magnet)),
        Stat::Growth => format!("Experience gained: {}", pct(s.growth)),
        Stat::Armor => format!("Damage blocked per hit: {}", num(s.armor)),
        Stat::Crit => format!("Critical strike chance: {}", pct(s.crit)),
        Stat::Strength => format!("Strength: {}", num(s.strength)),
        Stat::Agility => format!("Agility: {}", num(s.agility)),
        Stat::Intelligence => format!("Intelligence: {}", num(s.intelligence)),
        Stat::Damage => format!("Bonus flat damage: +{}", num(s.damage)),
        Stat::Reach => format!("Attack reach: {}", pct(s.reach)),
        Stat::SpellAmp => format!("Spell amplifier: {}", pct(s.spell_amp)),
        Stat::CritMult => format!("Crit multiplier: {}", pct(s.crit_mult)),
        Stat::DoubleHit => format!("Extra strike chance: {}", pct(s.double_hit)),
        Stat::FireAmp => format!("Fire damage: {}", pct(s.fire_amp)),
        Stat::FrostAmp => format!("Frost damage: {}", pct(s.frost_amp)),
        Stat::ShadowAmp => format!("Shadow damage: {}", pct(s.shadow_amp)),
        Stat::HolyAmp => format!("Holy damage: {}", pct(s.holy_amp)),
        Stat::NatureAmp => format!("Nature damage: {}", pct(s.nature_amp)),
        Stat::PhysAmp => format!("Physical damage: {}", pct(s.phys_amp)),
        Stat::LifeLeech => format!("Life leech: {}", pct(s.life_leech)),
        Stat::LifeOnKill => format!("Life on kill: {}", num(s.life_on_kill)),
        Stat::Thorns => format!("Thorns: {}", num(s.thorns)),
        Stat::Dodge => format!("Dodge chance: {}", pct(s.dodge.min(0.6))),
        Stat::Fortify => format!("Damage taken: -{}", pct(s.fortify.clamp(0.0, 0.6))),
        Stat::MagicFind => format!("Magic find: {}", pct(s.magic_find)),
        Stat::GoldFind => format!("Gold find: {}", pct(s.gold_find)),
        Stat::SkillLevels => format!("Skill levels: +{}", num(s.skill_levels)),
        Stat::Projectiles => format!("Extra projectiles: +{}", num(s.projectiles)),
        Stat::BossDamage => format!("Boss damage: {}", pct(s.boss_damage)),
    }
}

/// Local mod: an item's tooltip, its name in its quality colour.
fn item_tip(
    it: &super::items::Item,
    stats: &Stats,
    gear: &[Option<super::items::Item>],
    spells: Option<&crate::ui_action::Spells>,
    hint: &str,
) -> Vec<TipLine> {
    use super::items::ItemKind;
    let mut lines = match it.kind {
        ItemKind::Gear(slot) => {
            let mut l = vec![TipLine::new(it.name.clone(), it.rarity.color())
                .header()
                .right(format!("{} • iLvl {}", slot.label(), it.item_level), Color::WHITE)];
            for (k, &(stat, v)) in it.mods.iter().enumerate() {
                // Local mod: a unique's price (negative) in red.
                let c = if v < 0.0 { Color::srgb(1.0, 0.35, 0.35) } else { Color::srgb(0.12, 1.0, 0.0) };
                // Local mod (VISION 8.8): "(T2 prefix)" on the right; T1 orange, T2 purple.
                let tier = it.tiers.get(k).copied().unwrap_or(0);
                let mut line = TipLine::new(super::items::mod_text(stat, v), c);
                if tier > 0 {
                    let side = match super::items::affix_side(stat) {
                        Some(super::items::Side::Prefix) => "prefix",
                        Some(super::items::Side::Suffix) => "suffix",
                        None => "affix",
                    };
                    let tc = match tier {
                        1 => Color::srgb(1.0, 0.55, 0.15),
                        2 => Color::srgb(0.75, 0.45, 1.0),
                        super::items::CRAFTED_TIER => Color::srgb(0.55, 0.8, 1.0),
                        _ => Color::srgb(0.6, 0.6, 0.6),
                    };
                    // Local mod (VISION 9.4): the bench's affix reads "crafted prefix".
                    if tier == super::items::CRAFTED_TIER {
                        line = line.right(format!("crafted {side}"), tc);
                    } else {
                        line = line.right(format!("T{tier} {side}"), tc);
                    }
                } else if k == 0 {
                    line = line.right("implicit".to_string(), Color::srgb(0.6, 0.6, 0.6));
                }
                l.push(line);
            }
            // Local mod (VISION 12.1): the set block, lit by what is worn.
            for (text, c) in super::sets::tip_lines(it, gear) {
                l.push(TipLine::new(text, c));
            }
            l
        }
        ItemKind::Skill(key) => {
            let o = Owned {
                def: data::ability(key),
                level: it.level,
                cd: 0.0,
            };
            let mut l = ability_tip(&o, stats, spells);
            let prof = super::gems::ability_profile(o.def);
            l.insert(
                1,
                TipLine::new(
                    format!("Skill • {} [{}]", prof.school.label(), prof.tags.format()),
                    prof.school.color(),
                ),
            );
            l
        }
        ItemKind::Support(gem) => {
            let mut l = vec![
                TipLine::new(gem.name(), gem.color())
                    .header()
                    .right("Support Gem", Color::WHITE),
                TipLine::new(gem.tag_requirement(), TIP_GREY),
                TipLine::new(gem.summary(), GOLD),
            ];
            // Local mod (VISION 9.2): quality, and where to raise it.
            let q = super::gems::quality_text(it.level);
            if !q.is_empty() {
                l.push(TipLine::new(q, Color::srgb(0.55, 0.8, 1.0)));
            }
            l
        }
    };
    lines.push(TipLine::new(hint, DIM));
    lines
}

/// Local mod: a passive tree node's tooltip.
fn node_tip(i: usize, run: &Run) -> Vec<TipLine> {
    let Some(node) = super::tree::NODES.get(i) else {
        return Vec::new();
    };
    if i == 0 {
        return vec![
            TipLine::new("Origin", GOLD).header(),
            TipLine::new("Every path starts here.", Color::WHITE),
        ];
    }
    let state = if run.has_node(i) {
        ("Taken".to_string(), Color::srgb(0.12, 1.0, 0.0))
    } else if !run.can_take(i) {
        ("Take a connected node first".to_string(), DIM)
    } else if run.points == 0 {
        ("No passive points: level up to earn one".to_string(), DIM)
    } else {
        (format!("Click to take ({} points left)", run.points), Color::WHITE)
    };
    // Local mod (VISION 8.10): a mastery lists its three effects.
    if let Some(m) = super::tree::mastery_of(node.name) {
        let pick = usize::from(run.masteries[m]).min(2);
        let mut lines = vec![TipLine::new(node.name, super::cards::EPIC).header().right("Mastery", TIP_GREY)];
        for (k, (text, _)) in super::tree::MASTERIES[m].1.iter().enumerate() {
            let (mark, col) = if k == pick { ("> ", GOLD) } else { ("   ", DIM) };
            lines.push(TipLine::new(format!("{mark}{text}"), col));
        }
        let how = if run.has_node(i) {
            "Click to switch effect (free)".to_string()
        } else {
            state.0.clone()
        };
        lines.push(TipLine::new(how, state.1));
        return lines;
    }
    let tier = if node.keystone {
        "Keystone"
    } else if node.notable {
        "Notable"
    } else {
        node.sector.label()
    };
    let name_col = if node.keystone {
        super::cards::LEGENDARY
    } else if node.notable {
        super::cards::EPIC
    } else {
        Color::WHITE
    };
    vec![
        TipLine::new(node.name, name_col)
            .header()
            .right(tier, TIP_GREY),
        TipLine::new(super::items::mod_text(node.stat, node.value), GOLD),
    ]
    .into_iter()
    // Local mod: a keystone's bonus (gold) and price (red).
    .chain(super::tree::keystone_extras(node.name).iter().map(|&(st, v)| {
        let color = if v < 0.0 { Color::srgb(1.0, 0.35, 0.35) } else { GOLD };
        TipLine::new(super::items::mod_text(st, v), color)
    }))
    .chain(std::iter::once(TipLine::new(state.0, state.1)))
    .collect()
}

fn passive_tip(p: &PassiveDef, level: u8, stats: &Stats) -> Vec<TipLine> {
    let mut lines = vec![
        TipLine::new(p.name, Color::WHITE)
            .header()
            .right(format!("Rank {level}"), TIP_GREY),
        TipLine::new(passive_text(p.stat, p.per_level * f32::from(level)), GOLD),
        TipLine::new(stat_total(p.stat, stats), Color::WHITE),
    ];
    if level < data::MAX_PASSIVE_LEVEL {
        lines.push(TipLine::new("Next rank:", Color::WHITE));
        lines.push(TipLine::new(
            passive_text(p.stat, p.per_level * f32::from(level + 1)),
            GOLD,
        ));
    } else {
        lines.push(TipLine::new("Highest rank", DIM));
    }
    lines
}

/// The `GameTooltip` frame: `UI-Tooltip-Background` tiled under `UI-Tooltip-Border`, 16-unit edges
/// and 5-unit insets, its lines 10 units in. Returns the frame and its line column.
fn spawn_tooltip(
    commands: &mut Commands,
    assets: &mut benilla_assets::WorldAssets,
    images: &mut Assets<Image>,
    ui_scale: f32,
) -> (Entity, Entity) {
    use crate::glue::backdrop::{backdrop_border, backdrop_edges, tiled_bg_node};
    let bg = assets.sprite_texture("Interface\\Tooltips\\UI-Tooltip-Background", images);
    let edges = backdrop_edges(assets, "Interface\\Tooltips\\UI-Tooltip-Border", images);
    let mut body = Entity::PLACEHOLDER;
    let mut root = commands.spawn((
        GameTooltip,
        Node {
            position_type: PositionType::Absolute,
            max_width: Val::Px(300.0),
            ..default()
        },
        GlobalZIndex(1000),
        Visibility::Hidden,
        bevy::ui::FocusPolicy::Pass,
    ));
    if bg.is_none() || edges.is_none() {
        root.insert(BackgroundColor(TIP_FILL.with_alpha(0.95)));
    }
    root.with_children(|t| {
        if let Some(bg) = bg {
            t.spawn((
                tiled_bg_node(bg, 16.0, ui_scale, TIP_FILL),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(5.0),
                    right: Val::Px(5.0),
                    top: Val::Px(5.0),
                    bottom: Val::Px(5.0),
                    ..default()
                },
            ));
        }
        if let Some(edges) = &edges {
            backdrop_border(t, edges, 16.0, Color::WHITE);
        }
        body = t
            .spawn((
                TipBody,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    padding: UiRect::all(Val::Px(10.0)),
                    ..default()
                },
            ))
            .id();
    });
    (root.id(), body)
}

/// Hovering a build icon raises its `GameTooltip` under the icon, every number from the current
/// rank and stats, and what the next rank brings.
#[allow(clippy::too_many_arguments)]
pub(super) fn icon_tooltip(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    merchant: Res<super::town::MerchantStock>,
    stash: Res<super::town::Stash>,
    spells: Option<Res<crate::ui_action::Spells>>,
    font: Res<HudFont>,
    ui_scale: Res<UiScale>,
    mut assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
    slots: Query<(
        &Interaction,
        &TipFor,
        &ComputedNode,
        &bevy::ui::UiGlobalTransform,
    )>,
    mut frames: Query<(&mut Node, &mut Visibility), With<GameTooltip>>,
    mut built: Local<Option<(Entity, Entity)>>,
    mut shown: Local<Option<(TipFor, u32)>>,
) {
    let Some((frame, body)) = *built else {
        if let Some(assets) = assets.as_deref_mut() {
            *built = Some(spawn_tooltip(
                &mut commands,
                assets,
                &mut images,
                ui_scale.0,
            ));
        }
        return;
    };
    let Ok((mut node, mut vis)) = frames.get_mut(frame) else {
        return;
    };
    let hovered = slots
        .iter()
        .find(|(i, ..)| **i != Interaction::None)
        .filter(|_| *phase.get() != Phase::Menu);
    let Some((_, &tip, computed, at)) = hovered else {
        if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
        *shown = None;
        return;
    };
    // Physical pixels to the 768-unit canvas the `Val`s are on.
    let inv = computed.inverse_scale_factor;
    let (left, top) = (
        Val::Px((at.translation.x - computed.size().x / 2.0) * inv),
        Val::Px((at.translation.y + computed.size().y / 2.0) * inv + 4.0),
    );
    if node.left != left || node.top != top {
        node.left = left;
        node.top = top;
    }
    if *shown == Some((tip, run.version)) {
        if *vis != Visibility::Inherited {
            *vis = Visibility::Inherited;
        }
        return;
    }
    let stats = run.stats();
    let lines = match tip {
        TipFor::Ability(i) => run
            .abilities
            .get(i)
            .map(|o| ability_tip(o, &stats, spells.as_deref())),
        TipFor::Passive(i) => run
            .passives
            .get(i)
            .map(|&(p, level)| passive_tip(p, level, &stats)),
        TipFor::Gear(i) => run.inv.gear.get(i).cloned().flatten().map(|it| {
            item_tip(&it, &stats, &run.inv.gear, spells.as_deref(), "Click: take it off")
        }),
        TipFor::Skill(i) => run.inv.skills.get(i).cloned().flatten().map(|it| {
            let mut lines = item_tip(&it, &stats, &run.inv.gear, spells.as_deref(), "Click: take it off");
            // Local mod: progress toward the next rank earned through use.
            if let super::items::ItemKind::Skill(key) = it.kind {
                let text = if it.level >= data::MAX_ABILITY_LEVEL {
                    "Highest rank".to_string()
                } else {
                    let have = run.skill_xp.get(key).copied().unwrap_or(0.0);
                    let need = Run::skill_xp_needed(it.level);
                    format!("Rank progress: {} / {} XP", have as u32, need as u32)
                };
                lines.insert(lines.len() - 1, TipLine::new(text, Color::srgb(0.55, 0.8, 1.0)));
            }
            lines
        }),
        TipFor::Bag(i) => run.inv.bag.get(i).cloned().flatten().map(|it| {
            let hint = format!("Click: use   Right-click: sell for {} gold", it.value());
            let mut lines = item_tip(&it, &stats, &run.inv.gear, spells.as_deref(), &hint);
            if let super::items::ItemKind::Gear(slot) = it.kind {
                if let Some(worn) = &run.inv.gear[slot.index()] {
                    lines.insert(lines.len() - 1, TipLine::new(format!("Worn now: {}", worn.name), DIM));
                    // Local mod: Diablo-style comparison, one line per stat that would change.
                    let mut stats_seen: Vec<super::data::Stat> = Vec::new();
                    for &(st, _) in it.mods.iter().chain(worn.mods.iter()) {
                        if !stats_seen.contains(&st) {
                            stats_seen.push(st);
                        }
                    }
                    let sum = |m: &[(super::data::Stat, f32)], st| {
                        m.iter().filter(|(x, _)| *x == st).map(|(_, v)| *v).sum::<f32>()
                    };
                    for st in stats_seen {
                        let d = sum(&it.mods, st) - sum(&worn.mods, st);
                        if d.abs() < 1e-4 {
                            continue;
                        }
                        let text = super::items::mod_text(st, d.abs());
                        let (mark, color) = if d > 0.0 {
                            ("", Color::srgb(0.12, 1.0, 0.0))
                        } else {
                            ("", Color::srgb(1.0, 0.3, 0.3))
                        };
                        let text = if d > 0.0 { text } else { text.replacen('+', "-", 1) };
                        lines.insert(lines.len() - 1, TipLine::new(format!("{mark}{text}"), color));
                    }
                }
            }
            lines
        }),
        TipFor::Node(i) => Some(node_tip(i, &run)),
        TipFor::AdminSkill(key) => {
            let rank = run
                .abilities
                .iter()
                .find(|o| o.def.key == key)
                .map_or(1, |o| o.level);
            Some(item_tip(
                &super::items::Item::skill(key, rank),
                &stats,
                &run.inv.gear,
                spells.as_deref(),
                "Click: slot or rank up",
            ))
        }
        TipFor::Potion(k) => super::potions::BELT.get(k).map(|p| {
            vec![
                TipLine::new(
                    super::potions::name_of(k, run.potion_mods[k]),
                    Color::srgb(1.0, 0.82, 0.25),
                )
                .header()
                .right(format!("Shift+{}", k + 1), Color::WHITE),
                TipLine::new(p.summary, Color::srgb(0.12, 1.0, 0.0)),
                TipLine::new(
                    match run.potion_mods[k] {
                        0 => "No mod yet: bosses and champions drop reagents".to_string(),
                        m => format!("Mod: {}", super::potions::mod_blurb(m)),
                    },
                    Color::srgb(0.55, 0.85, 1.0),
                ),
                TipLine::new(
                    {
                        let (cost, max, _) = super::potions::numbers(k, run.potion_mods[k]);
                        format!(
                            "Charges {:.0} / {:.0}, {:.0} per use. Kills refill it; town fills it.",
                            run.potion_charges[k], max, cost
                        )
                    },
                    TIP_GREY,
                ),
            ]
        }),
        TipFor::Merchant(i) => merchant.items.get(i).cloned().flatten().map(|it| {
            // Local mod: the featured ware's premium shows in its tooltip too.
            let price = merchant.price(i, &it);
            let hint = format!("Click: buy for {price} gold");
            item_tip(&it, &stats, &run.inv.gear, spells.as_deref(), &hint)
        }),
        TipFor::Stash(i) => stash.slots.get(i).cloned().flatten().map(|it| {
            item_tip(&it, &stats, &run.inv.gear, spells.as_deref(), "Click: withdraw to your bag")
        }),
        TipFor::Support(gem) => Some(vec![
            TipLine::new(gem.name(), gem.color())
                .header()
                .right("Support Gem", Color::WHITE),
            TipLine::new(gem.tag_requirement(), TIP_GREY),
            TipLine::new(gem.summary(), GOLD),
            TipLine::new("Click socketed gem to return to backpack", DIM),
        ]),
        TipFor::Socket(i, s) => run.inv.supports.get(i).and_then(|r| r.get(s)).copied().flatten().map(|gem| {
            let q = run.inv.quality.get(i).and_then(|r| r.get(s)).copied().unwrap_or(0);
            let mut l = vec![
                TipLine::new(gem.name(), gem.color())
                    .header()
                    .right("Support Gem", Color::WHITE),
                TipLine::new(gem.tag_requirement(), TIP_GREY),
                TipLine::new(gem.summary(), GOLD),
            ];
            let qt = super::gems::quality_text(q);
            if !qt.is_empty() {
                l.push(TipLine::new(qt, Color::srgb(0.55, 0.8, 1.0)));
            }
            l.push(TipLine::new("Click socketed gem to return to backpack", DIM));
            l
        }),
        TipFor::Mobility => run.mobility().map(|m| {
            vec![
                TipLine::new(spell_name(spells.as_deref(), m.spell, m.name), Color::WHITE).header(),
                TipLine::new("Press F", Color::WHITE)
                    .right(format!("{} sec cooldown", num(m.cooldown)), Color::WHITE),
                TipLine::new(m.desc, GOLD),
            ]
        }),
    };
    let Some(lines) = lines else { return };
    *shown = Some((tip, run.version));
    // Shown from the next frame, once the new lines have laid out.
    *vis = Visibility::Hidden;
    let f = &font.0;
    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|b| {
        for line in lines {
            let face = |s: String, size: f32, color: Color| {
                (
                    Text::new(s),
                    TextFont {
                        font: f.clone(),
                        font_size: size,
                        ..default()
                    },
                    TextColor(color),
                    TextShadow {
                        offset: Vec2::splat(1.0),
                        color: Color::BLACK,
                    },
                )
            };
            b.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(16.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn(face(line.left, line.size, line.color));
                if let Some((text, color)) = line.right {
                    row.spawn((
                        face(text, line.size, color),
                        TextLayout::new(Justify::Right, LineBreak::NoWrap),
                    ));
                }
            });
        }
    });
}

#[allow(clippy::type_complexity)]
pub(super) fn show_panels(
    phase: Res<State<Phase>>,
    mut roots: ParamSet<(
        Query<(&mut Visibility, &mut Node), With<MenuRoot>>,
        Query<(&mut Visibility, &mut Node), With<HudRoot>>,
        Query<(&mut Visibility, &mut Node), With<LevelUpRoot>>,
        Query<(&mut Visibility, &mut Node), With<PauseRoot>>,
        Query<(&mut Visibility, &mut Node), With<OverRoot>>,
    )>,
) {
    let p = *phase.get();
    // A hidden panel leaves the layout too: a merely invisible button still takes clicks.
    let set = |(mut v, mut node): (Mut<Visibility>, Mut<Node>), on: bool| {
        let want = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
        let display = if on { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    };
    for root in &mut roots.p0() {
        set(root, p == Phase::Menu);
    }
    for root in &mut roots.p1() {
        set(root, p != Phase::Menu && p != Phase::GameOver);
    }
    for root in &mut roots.p2() {
        set(root, p == Phase::LevelUp);
    }
    for root in &mut roots.p3() {
        set(root, p == Phase::Paused);
    }
    for root in &mut roots.p4() {
        set(root, p == Phase::GameOver);
    }
}

#[cfg(test)]
mod header_tests {
    use super::*;

    #[test]
    fn the_header_plate_puts_each_part_on_its_own_line() {
        let road = HeaderParts {
            title: "Westfall".into(),
            tier: "  ·  T4".into(),
            mods: "Swift · Brutal".into(),
            status: "Area lv 12  ·  Packs 3/40  ·  Boss 120 yd NE".into(),
            ..default()
        };
        assert_eq!(header_span(&road, HeaderPart::Mods).0, "\nSwift · Brutal");
        assert_eq!(header_span(&road, HeaderPart::Objective).0, "", "no objective, no empty line");
        assert_eq!(header_span(&road, HeaderPart::Tier), ("  ·  T4".to_string(), HEAD_TIER));
        let town = HeaderParts {
            title: "Goldshire".into(),
            tier: "  ·  Town".into(),
            town: true,
            ..default()
        };
        assert_eq!(header_span(&town, HeaderPart::Tier).1, HEAD_TOWN);
        assert_eq!(header_span(&town, HeaderPart::Status).0, "");
        let won = HeaderParts {
            status: "Boss slain! The exit portal is open.".into(),
            won: true,
            ..default()
        };
        assert_eq!(header_span(&won, HeaderPart::Status).1, HEAD_WON);
    }
}
