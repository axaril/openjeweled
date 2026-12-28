//! All that a game of poker keeps track of, beside the board or above it: the score, the hand, what each
//! hand pays and which of them are under a skull, the skull eliminator, the countdown to the next skull and
//! the odds of the coin. The coin itself is flipped over the board.

use crate::ui::{
    Places,
    kit::{
        ACCENT, Filling, INK, MUTED, NOTE, Painter, approach, filling, panel, set_text, text,
        with_commas,
    },
    places::STRIP_GAP,
    shown::When,
    status::{Field, StatusLabel, spawn_score, spawn_score_number},
};
use crate::{
    Frame,
    game::Game,
    graphics::{effects::GOLDEN, gem},
    sim::{COLORS, Card, HAND, Poker, Rank, Variant},
    window::layout::{BOARD, BOARD_SIZE, Orientation, at, visible_if, z},
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::f32::consts::{PI, TAU};

/// In portrait, how much more room there is above the panels than in other games.
pub const HEADROOM: f32 = 160.0;

/// For the result.
pub const HANDS: Field = Field::new(|game| Some(poker(game)?.hands()), with_commas);
pub const BEST_HAND: Field = Field::new(
    |game| poker(game)?.best().map(|rank| rank as u32),
    |rank| Rank::ALL[rank as usize].name().to_string(),
);
pub const BUSTED: Field = Field::new(|game| Some(poker(game)?.busted()), with_commas);
pub const FLIPS: Field = Field::new(|game| Some(poker(game)?.flips()), with_commas);

/// Which hand it is. One that is full counts as played already.
const HAND_NUMBER: Field = Field::new(
    |game| {
        let poker = poker(game)?;
        Some(if poker.is_full() {
            poker.hands().max(1)
        } else {
            poker.hands() + 1
        })
    },
    |number| format!("#{number}"),
);
/// How full the bars are, in percent.
const ELIMINATOR: Field = Field::new(|game| Some(poker(game)?.eliminator()), percent);
const THREAT: Field = Field::new(|game| Some((poker(game)?.threat() * 100.0) as u32), percent);
const ODDS: Field = Field::new(
    |game| Some(poker(game)?.odds()),
    |odds| match odds {
        0 => "NONE".to_string(),
        1 => "CERTAIN".to_string(),
        _ => format!("1 IN {odds}"),
    },
);

fn poker(game: &Game) -> Option<&Poker> {
    game.visible_sim().poker()
}

fn percent(value: u32) -> String {
    format!("{value}%")
}

/// What is under a skull, and the bar that fills up to the next one.
const DANGER: Color = Color::srgb(0.95, 0.36, 0.30);
/// Behind a card that has been dealt, and behind a place for one.
const DEALT: Color = Color::srgba(0.906, 0.898, 0.894, 0.14);
const EMPTY: Color = Color::srgba(0.906, 0.898, 0.894, 0.04);
/// Behind the bars.
const GROOVE: Color = Color::srgba(0.906, 0.898, 0.894, 0.08);
/// The room before the name of a hand, for its skull, and the size of that, before scaling.
const SKULL_ROOM: f32 = 34.0;
const SKULL: f32 = 24.0;
/// How quickly the bars follow the game, as a part of the way per second.
const HASTE: f32 = 9.0;
/// The size of the coin, and how many times it turns before it lies.
const COIN: f32 = 300.0;
const TURNS: f32 = 5.0;

/// The names of the hands from the top, and then the odds.
const ROWS: usize = Rank::ALL.len() + 1;

/// Where everything is in one orientation.
struct Table {
    scale: f32,
    /// The panel of the hand and that of the rest. They may be one.
    panels: Vec<Rect>,
    /// The left end of the heading of the hand, and how wide its panel is inside.
    heading: Vec2,
    width: f32,
    /// The middle of the first card, their size, and from one to the next.
    card: Vec2,
    card_size: Vec2,
    pitch: f32,
    /// The left ends of the rows, and how wide they are.
    rows: [Vec2; ROWS],
    row_width: f32,
    /// The skull eliminator and the countdown. Each has its label above it.
    bars: [Rect; 2],
}

/// The strip with the score in portrait, where it has to share the width with the hand.
fn portrait_score() -> Rect {
    let top_left = BOARD - Vec2::Y * PORTRAIT_TOP;
    Rect::from_corners(top_left, top_left + Vec2::new(HALF, STRIP))
}

/// How far above the board everything begins in portrait, the height of the strips there, and their
/// width.
const PORTRAIT_TOP: f32 = 444.0;
const STRIP: f32 = 170.0;
const HALF: f32 = (BOARD_SIZE - STRIP_GAP) / 2.0;

impl Table {
    fn of(on: Orientation, places: &Places) -> Self {
        match on {
            Orientation::Landscape => Self::landscape(places),
            Orientation::Portrait => Self::portrait(),
        }
    }

    /// Between the score and the buttons.
    fn landscape(places: &Places) -> Self {
        let corner = Vec2::new(places.score.min.x, places.score.max.y + STRIP_GAP);
        let end = Vec2::new(places.score.max.x, places.debug.area(0).min.y - STRIP_GAP);
        let (heading, width) = places.inside(Rect::from_corners(corner, end));
        let from = |down: f32| Vec2::new(heading.x, corner.y + down);
        let bar = |down: f32| Rect::from_corners(from(down), from(down + 14.0) + Vec2::X * width);
        Self {
            scale: 1.0,
            panels: vec![Rect::from_corners(corner, end)],
            heading,
            width,
            card: from(112.0) + Vec2::X * 36.0,
            card_size: Vec2::new(72.0, 104.0),
            pitch: (width - 72.0) / (HAND - 1) as f32,
            rows: std::array::from_fn(|i| from(200.0 + 38.0 * i as f32)),
            row_width: width,
            bars: [bar(533.0), bar(588.0)],
        }
    }

    /// Everything between the top of the view and the board: the hand is beside the score, and the rest
    /// below them in two columns.
    fn portrait() -> Self {
        const SCALE: f32 = 1.25;
        const INSET: f32 = 30.0;
        const GAP: f32 = 44.0;
        let score = portrait_score();
        let hand = Rect::from_corners(
            Vec2::new(score.max.x + STRIP_GAP, score.min.y),
            Vec2::new(BOARD.x + BOARD_SIZE, score.max.y),
        );
        let below = Rect::from_corners(
            Vec2::new(BOARD.x, score.max.y + STRIP_GAP),
            Vec2::new(BOARD.x + BOARD_SIZE, BOARD.y - 16.0),
        );
        let row_width = (BOARD_SIZE - 2.0 * INSET - GAP) / 2.0;
        let from = |column: usize, down: f32| {
            below.min + Vec2::new(INSET + column as f32 * (row_width + GAP), down)
        };
        let bar = |column| {
            let corner = from(column, 200.0);
            Rect::from_corners(corner, corner + Vec2::new(row_width, 18.0))
        };
        let width = hand.width() - 2.0 * INSET;
        Self {
            scale: SCALE,
            panels: vec![hand, below],
            heading: hand.min + Vec2::new(INSET, 30.0),
            width,
            card: hand.min + Vec2::new(INSET + 40.0, 104.0),
            card_size: Vec2::new(80.0, 104.0),
            pitch: (width - 80.0) / (HAND - 1) as f32,
            rows: std::array::from_fn(|i| from(i / 4, 26.0 + 38.0 * (i % 4) as f32)),
            row_width,
            bars: [bar(0), bar(1)],
        }
    }
}

/// The place of a card, and what lies there.
#[derive(Component)]
struct Slot(usize);

/// A gem on such a card, one for each colour it may stand for.
#[derive(Component)]
struct CardGem {
    slot: usize,
    color: usize,
    /// How wide the card is.
    width: f32,
}

/// What a card adds to the hand.
#[derive(Component)]
struct CardBonus(usize);

/// What is in the row of a hand.
#[derive(Component)]
enum Entry {
    /// Its name and its points, in this colour unless it stands out.
    Text(Rank, Color),
    Skull(Rank),
}

#[derive(Component, Clone, Copy)]
enum Bar {
    Eliminator,
    Threat,
}

#[derive(Component)]
struct CoinSide;

/// The two sides of the coin.
#[derive(Resource)]
struct CoinArt {
    clover: Handle<Image>,
    skull: Handle<Image>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
        Update,
        (
            (show_cards, show_bonuses, mark_hands, fill_bars, flip_coin)
                .run_if(|game: Res<Game>| poker(&game).is_some()),
            // Gone with the game.
            hide_coin.run_if(|game: Res<Game>| poker(&game).is_none()),
        )
            .in_set(Frame::Draw),
    );
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<gem::GemMaterial>>,
) {
    let skull = images.add(paint(64, |p| {
        is_skull(p / 0.95).then_some(LinearRgba::WHITE)
    }));
    // Not those of the board, which are cut off at its top and lit by its special gems.
    let gems = gem::build(&mut meshes, &mut materials, 1e6);
    for (on, places) in Places::all() {
        let shown = When::Playing(Variant::Poker).on(on);
        let table = Table::of(on, &places);
        if on == Orientation::Landscape {
            spawn_score(
                &mut Painter::new(&mut commands, shown, places.scale),
                &places,
                None,
            );
        } else {
            let mut painter = Painter::new(&mut commands, shown, table.scale);
            let area = portrait_score();
            painter.panel(panel::strip(area));
            let left = area.min + Vec2::new(30.0, 42.0);
            painter.label("SCORE", left);
            spawn_score_number(&mut painter, left, area.width() - 60.0);
        }
        let mut painter = Painter::new(&mut commands, shown, table.scale);
        for &area in &table.panels {
            painter.panel(panel::strip(area));
        }
        spawn_hand(&mut painter, &table, &gems);
        spawn_rows(&mut painter, &table, &skull);
        spawn_bars(&mut painter, &table);
    }

    let face = |is_mark: fn(Vec2) -> bool, ground: Color, mark: Color| {
        paint(256, move |p| {
            let color = if p.length() > 1.0 {
                return None;
            } else if p.length() > 0.88 || is_mark(p / 0.62) {
                mark
            } else {
                ground
            };
            Some(color.to_linear())
        })
    };
    let green = Color::srgb(0.10, 0.36, 0.20);
    let clover = images.add(face(is_clover, green, GOLDEN));
    let skull = images.add(face(is_skull, Color::srgb(0.32, 0.07, 0.08), INK));
    commands.spawn((
        CoinSide,
        Sprite {
            image: clover.clone(),
            custom_size: Some(Vec2::splat(COIN)),
            ..default()
        },
        at(BOARD + BOARD_SIZE / 2.0, z::POPUPS),
        Visibility::Hidden,
    ));
    commands.insert_resource(CoinArt { clover, skull });
}

fn spawn_hand(
    painter: &mut Painter,
    table: &Table,
    gems: &[(Handle<Mesh>, Handle<gem::GemMaterial>); COLORS],
) {
    painter.label("HAND", table.heading);
    let right = table.heading + Vec2::X * table.width;
    let number = StatusLabel::new(HAND_NUMBER);
    painter.text_to(right, "", NOTE, INK).insert(number);
    let size = table.card_size;
    for slot in 0..HAND {
        let middle = table.card + Vec2::X * table.pitch * slot as f32;
        painter
            .spawn(middle, (Slot(slot), Sprite::from_color(EMPTY, size)))
            .with_children(|card| {
                for (color, (mesh, material)) in gems.iter().enumerate() {
                    card.spawn((
                        CardGem {
                            slot,
                            color,
                            width: size.x,
                        },
                        Mesh2d(mesh.clone()),
                        MeshMaterial2d(material.clone()),
                        gem::pack(0.0, 1.0, 0.0),
                        Transform::from_xyz(0.0, 0.0, 1.0 + 0.01 * color as f32),
                        Visibility::Hidden,
                    ));
                }
                card.spawn((
                    CardBonus(slot),
                    text("", 20.0, 0.0, GOLDEN),
                    Transform::from_xyz(0.0, 14.0 - size.y / 2.0, 2.0),
                ));
            });
    }
}

/// What each hand pays, the highest first, and below them the odds of the coin.
fn spawn_rows(painter: &mut Painter, table: &Table, skull: &Handle<Image>) {
    let scale = table.scale;
    let name_at = |row: usize| table.rows[row] + Vec2::X * SKULL_ROOM * scale;
    let end = |row: usize| table.rows[row] + Vec2::X * table.row_width;
    for (row, rank) in Rank::ALL.into_iter().rev().enumerate() {
        let name = rank.name().to_uppercase();
        painter
            .text_from(name_at(row), &name, NOTE, MUTED)
            .insert(Entry::Text(rank, MUTED));
        painter
            .text_to(end(row), &with_commas(rank.points()), NOTE, INK)
            .insert(Entry::Text(rank, INK));
        painter.spawn(
            table.rows[row] + Vec2::X * SKULL / 2.0 * scale,
            (
                Entry::Skull(rank),
                Sprite {
                    image: skull.clone(),
                    color: Color::NONE,
                    custom_size: Some(Vec2::splat(SKULL * scale)),
                    ..default()
                },
            ),
        );
    }
    let last = ROWS - 1;
    painter.text_from(name_at(last), "CLOVER ODDS", NOTE, MUTED);
    let odds = StatusLabel::new(ODDS);
    painter.text_to(end(last), "", NOTE, INK).insert(odds);
}

fn spawn_bars(painter: &mut Painter, table: &Table) {
    let kinds = [
        ("SKULL ELIMINATOR", Bar::Eliminator, ELIMINATOR),
        ("NEXT SKULL", Bar::Threat, THREAT),
    ];
    for ((title, bar, field), area) in kinds.into_iter().zip(table.bars) {
        let label = area.min - Vec2::Y * 15.0 * table.scale;
        painter.label(title, label);
        let right = Vec2::new(area.max.x, label.y);
        let value = StatusLabel::new(field);
        painter.text_to(right, "", NOTE * 0.9, INK).insert(value);
        painter.spawn(area.center(), Sprite::from_color(GROOVE, area.size()));
        painter
            .spawn_placed(filling(area, z::HUD + 0.5))
            .insert(bar);
    }
}

fn card_in(game: &Game, slot: usize) -> Option<Card> {
    poker(game)?.cards()[slot]
}

/// Where the gem in this place of so many is on a card, from its middle, and its size. Both are relative to
/// the width of the card.
fn arrange(index: usize, count: usize) -> (Vec2, f32) {
    match count {
        1 => (Vec2::ZERO, 0.9),
        2 => {
            let side = if index == 0 { -1.0 } else { 1.0 };
            (Vec2::new(0.17, -0.27) * side, 0.62)
        }
        // A wild card has them in a ring.
        _ => {
            let angle = TAU * index as f32 / count as f32;
            (Vec2::from_angle(angle) * 0.33, 0.3)
        }
    }
}

fn show_cards(
    game: Res<Game>,
    mut slots: Query<(&Slot, &mut Sprite)>,
    mut gems: Query<(&CardGem, &mut Transform, &mut Visibility)>,
) {
    for (&Slot(slot), mut sprite) in &mut slots {
        let is_dealt = card_in(&game, slot).is_some();
        let color = if is_dealt { DEALT } else { EMPTY };
        if sprite.color != color {
            sprite.color = color;
        }
    }
    for (gem, mut place, mut visibility) in &mut gems {
        let colors: Vec<usize> = card_in(&game, gem.slot)
            .into_iter()
            .flat_map(Card::colors)
            .collect();
        let index = colors.iter().position(|&color| color == gem.color);
        let shown = if index.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(shown);
        if let Some(index) = index {
            let (middle, size) = arrange(index, colors.len());
            let next = Transform {
                translation: (middle * gem.width).extend(place.translation.z),
                // A gem goes from -1 to 1.
                scale: Vec3::splat(size * gem.width / 2.0),
                ..default()
            };
            place.set_if_neq(next);
        }
    }
}

fn show_bonuses(game: Res<Game>, mut bonuses: Query<(&CardBonus, &mut Text2d)>) {
    for (&CardBonus(slot), mut text) in &mut bonuses {
        let bonus = card_in(&game, slot).map_or(0, Card::bonus);
        let content = if bonus > 0 {
            format!("+{bonus}")
        } else {
            String::new()
        };
        set_text(&mut text, content);
    }
}

/// The hand that the cards make so far stands out, and so do those under a skull.
fn mark_hands(
    game: Res<Game>,
    mut entries: Query<(&Entry, Option<&mut TextColor>, Option<&mut Sprite>)>,
) {
    let Some(poker) = poker(&game) else {
        return;
    };
    let standing = poker.standing();
    for (entry, text, sprite) in &mut entries {
        match *entry {
            Entry::Text(rank, usual) => {
                let color = match (standing == Some(rank), poker.has_skull(rank)) {
                    (true, false) => GOLDEN,
                    (true, true) => DANGER,
                    (false, false) => usual,
                    (false, true) => DANGER.with_alpha(0.55),
                };
                if let Some(mut text) = text {
                    text.set_if_neq(TextColor(color));
                }
            }
            Entry::Skull(rank) => {
                let color = if poker.has_skull(rank) {
                    DANGER
                } else {
                    Color::NONE
                };
                if let Some(mut sprite) = sprite
                    && sprite.color != color
                {
                    sprite.color = color;
                }
            }
        }
    }
}

fn fill_bars(
    game: Res<Game>,
    time: Res<Time>,
    mut shown: Local<[f32; 2]>,
    mut bars: Query<(&Bar, &Filling, &mut Sprite)>,
) {
    let Some(poker) = poker(&game) else {
        return;
    };
    let targets = [poker.eliminator() as f32 / 100.0, poker.threat()];
    for (shown, target) in shown.iter_mut().zip(targets) {
        *shown = approach(*shown, target, HASTE * time.delta_secs());
    }
    for (&bar, filling, mut sprite) in &mut bars {
        let color = match bar {
            Bar::Eliminator => ACCENT,
            Bar::Threat => DANGER,
        };
        filling.fill(&mut sprite, shown[bar as usize], color);
    }
}

/// How far the coin has turned, in radians, and whether it shows the clover.
fn turned(spun: f32, is_clover: bool) -> (f32, bool) {
    // Slower towards the end.
    let way = 1.0 - (1.0 - spun).powi(2);
    let half = if is_clover { 0.0 } else { PI };
    let angle = way * (TAU * TURNS + half);
    (angle, angle.cos() >= 0.0)
}

fn flip_coin(
    game: Res<Game>,
    art: Res<CoinArt>,
    coin: Single<(&mut Sprite, &mut Transform, &mut Visibility), With<CoinSide>>,
) {
    let (mut sprite, mut place, mut visibility) = coin.into_inner();
    let now = poker(&game).and_then(Poker::coin);
    // The result has the middle of the screen for itself.
    let now = now.filter(|_| !game.is_over());
    visibility.set_if_neq(visible_if(now.is_some()));
    let Some(coin) = now else { return };
    let (angle, is_clover) = turned(coin.spun, coin.is_clover);
    place.scale.x = angle.cos().abs().max(0.03);
    let side = if is_clover { &art.clover } else { &art.skull };
    if sprite.image != *side {
        sprite.image = side.clone();
    }
}

fn hide_coin(mut coin: Single<&mut Visibility, With<CoinSide>>) {
    coin.set_if_neq(Visibility::Hidden);
}

/// Whether a point is on a clover with four leaves that goes from -1 to 1, with y up.
fn is_clover(p: Vec2) -> bool {
    let leaf = p.abs() - Vec2::splat(0.4);
    let stem = Vec2::new((p.x - 0.25 * p.y * p.y).abs(), p.y);
    leaf.length() < 0.38 || stem.x < 0.07 && (-1.0..0.0).contains(&stem.y)
}

/// The same for a skull.
fn is_skull(p: Vec2) -> bool {
    let is_head = (p - Vec2::new(0.0, 0.22)).length() < 0.76;
    let is_jaw = p.x.abs() < 0.42 && (-0.92..0.0).contains(&p.y);
    let is_eye = (Vec2::new(p.x.abs(), p.y) - Vec2::new(0.32, 0.12)).length() < 0.2;
    let is_nose = (-0.3..-0.1).contains(&p.y) && p.x.abs() < (-0.1 - p.y) * 0.6;
    let is_gap = p.y < -0.6 && (p.x.abs() - 0.15).abs() < 0.04;
    (is_head || is_jaw) && !is_eye && !is_nose && !is_gap
}

/// A square picture of what has a colour at each point from -1 to 1, with y up. The edges are smooth.
fn paint(size: u32, color: impl Fn(Vec2) -> Option<LinearRgba>) -> Image {
    const RAYS: u32 = 4;
    let rays = (size * RAYS) as f32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut sum = Vec4::ZERO;
            for ray in 0..RAYS * RAYS {
                let place = UVec2::new(x * RAYS + ray % RAYS, y * RAYS + ray / RAYS);
                let p = (place.as_vec2() + 0.5) / rays * 2.0 - 1.0;
                sum += color(Vec2::new(p.x, -p.y)).map_or(Vec4::ZERO, |color| color.to_vec4());
            }
            let alpha = sum.w / (RAYS * RAYS) as f32;
            let color = (sum.truncate() / sum.w.max(1.0)).extend(alpha);
            data.extend(Srgba::from(LinearRgba::from_vec4(color)).to_u8_array());
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::layout::SIDEBAR;

    #[test]
    fn everything_is_in_its_panel_and_off_the_board() {
        for (on, places) in Places::all() {
            let table = Table::of(on, &places);
            let board = Rect::from_corners(BOARD, BOARD + BOARD_SIZE);
            let view = on.view(HEADROOM);
            for panel in &table.panels {
                assert!(view.contains(panel.min) && view.contains(panel.max));
                assert!(panel.intersect(board).is_empty(), "{on:?}");
                assert!(panel.width() >= SIDEBAR || on == Orientation::Portrait);
            }
            let is_inside = |p: Vec2| table.panels.iter().any(|panel| panel.contains(p));
            for slot in 0..HAND {
                let middle = table.card + Vec2::X * table.pitch * slot as f32;
                let half = table.card_size / 2.0;
                assert!(is_inside(middle - half) && is_inside(middle + half));
            }
            assert!(table.pitch > table.card_size.x);
            for row in table.rows {
                assert!(is_inside(row) && is_inside(row + Vec2::X * table.row_width));
            }
            for bar in table.bars {
                assert!(is_inside(bar.min) && is_inside(bar.max));
            }
        }
    }

    #[test]
    fn the_coin_lies_flat_on_the_right_side() {
        for is_clover in [false, true] {
            let (angle, shown) = turned(1.0, is_clover);
            assert_eq!(shown, is_clover);
            assert!((angle.cos().abs() - 1.0).abs() < 0.001);
        }
    }
}
