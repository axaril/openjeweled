//! Sections of a dialog that unfold, one at a time.
//!
//! Put an [`Accordion`] on the panel of a dialog, and spawn everything on it where it belongs with all sections
//! folded, as a [`Member`]. The dialog then grows up and down alike as a section unfolds, so that it
//! stays in the middle. To unfold one, call [`Accordion::open`] in a system before [`Unfolds`].

use super::{
    motion::{LONGEST_FRAME, ease_in_out},
    panel::Panel,
};
use crate::Frame;
use bevy::{ecs::schedule::common_conditions::any_match_filter, prelude::*};

/// How long a section takes to unfold and to fold, in seconds.
const UNFOLD: f32 = 0.3;

/// When the accordions move, in [`Frame::Draw`].
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Unfolds;

#[derive(Component, Clone, PartialEq, Debug)]
pub struct Accordion {
    sections: Vec<Section>,
    open: Option<usize>,
    /// Everything else here is before scaling.
    scale: f32,
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
struct Section {
    /// Its height when it is unfolded.
    height: f32,
    /// How far it is unfolded, from 0 to 1, at a steady pace.
    progress: f32,
}

impl Section {
    /// Its height at the moment.
    fn now(&self) -> f32 {
        ease_in_out(self.progress) * self.height
    }
}

/// What moves as one. Sections are counted from 0, at the top.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    /// The heading of a section. That of the first moves with all that is above it.
    Head(usize),
    /// What is in a section.
    Body(usize),
    /// The rule below a section that is unfolded. Without it, it would be on top of the one above.
    End(usize),
    /// Everything below the last section.
    Foot,
}

/// Belongs to an accordion.
#[derive(Component, Clone, Copy)]
#[require(Shift)]
pub struct Member {
    pub of: Entity,
    pub piece: Piece,
}

/// How far a part of a dialog is from where it was spawned.
#[derive(Component, Clone, Copy, PartialEq, Default, Debug)]
pub struct Shift {
    /// In design space.
    pub down: f32,
    pub is_hidden: bool,
}

/// A text in a section, which fades in as the section unfolds over it.
#[derive(Component)]
pub struct Uncovered {
    /// Once the section is this high, and once it is higher by `over`, before scaling.
    pub from: f32,
    pub over: f32,
    pub color: Color,
}

impl Uncovered {
    fn opacity(&self, height: f32) -> f32 {
        ((height - self.from) / self.over).clamp(0.0, 1.0)
    }
}

impl Accordion {
    pub fn new(sections: usize, scale: f32) -> Self {
        Self {
            sections: vec![Section::default(); sections],
            open: None,
            scale,
        }
    }

    /// Unfold this section and fold the others, or fold them all.
    pub fn open(&mut self, section: Option<usize>) {
        self.open = section;
    }

    /// Say how high a section is when it is unfolded, before scaling.
    pub fn set_height(&mut self, section: usize, height: f32) {
        self.sections[section].height = height;
    }

    /// Skip whatever is on its way.
    pub fn settle(&mut self) {
        self.advance(1.0);
    }

    /// Go on by such a part of the whole way.
    fn advance(&mut self, part: f32) {
        for (i, section) in self.sections.iter_mut().enumerate() {
            let change = if self.open == Some(i) { part } else { -part };
            section.progress = (section.progress + change).clamp(0.0, 1.0);
        }
    }

    fn is_moving(&self) -> bool {
        self.sections.iter().enumerate().any(|(i, section)| {
            let target = if self.open == Some(i) { 1.0 } else { 0.0 };
            section.progress != target
        })
    }

    /// The height of the first so many sections at the moment.
    fn above(&self, count: usize) -> f32 {
        self.sections[..count].iter().map(Section::now).sum()
    }

    /// How much higher the dialog is at the moment than with all folded, in design space.
    pub fn room(&self) -> f32 {
        self.above(self.sections.len()) * self.scale
    }

    /// How far down a piece is at the moment from where it is with all folded, in design space.
    pub fn down(&self, piece: Piece) -> f32 {
        let above = match piece {
            Piece::Head(i) | Piece::Body(i) => self.above(i),
            Piece::End(i) => self.above(i + 1),
            Piece::Foot => self.above(self.sections.len()),
        };
        above * self.scale - self.room() / 2.0
    }

    fn shift(&self, piece: Piece) -> Shift {
        let is_hidden = match piece {
            Piece::Body(i) | Piece::End(i) => self.sections[i].now() == 0.0,
            Piece::Head(_) | Piece::Foot => false,
        };
        Shift {
            down: self.down(piece),
            is_hidden,
        }
    }
}

pub fn plugin(app: &mut App) {
    let has_moved = any_match_filter::<Changed<Accordion>>;
    app.configure_sets(Update, Unfolds.in_set(Frame::Draw))
        .add_systems(
            Update,
            (
                advance,
                (stretch, arrange).run_if(has_moved),
                uncover.run_if(has_moved.or_else(any_match_filter::<Changed<Uncovered>>)),
            )
                .chain()
                .in_set(Unfolds),
        );
}

fn advance(time: Res<Time<Real>>, mut accordions: Query<&mut Accordion>) {
    let part = time.delta_secs().min(LONGEST_FRAME) / UNFOLD;
    for mut accordion in &mut accordions {
        if accordion.is_moving() {
            accordion.advance(part);
        }
    }
}

fn stretch(mut panels: Query<(&Accordion, &mut Panel), Changed<Accordion>>) {
    for (accordion, mut panel) in &mut panels {
        panel.stretch(accordion.room());
    }
}

fn arrange(
    accordions: Query<&Accordion, Changed<Accordion>>,
    mut members: Query<(&Member, &mut Shift)>,
) {
    for (member, mut shift) in &mut members {
        if let Ok(accordion) = accordions.get(member.of) {
            shift.set_if_neq(accordion.shift(member.piece));
        }
    }
}

fn uncover(accordions: Query<&Accordion>, mut texts: Query<(&Member, &Uncovered, &mut TextColor)>) {
    for (member, uncovered, mut color) in &mut texts {
        if let Piece::Body(i) = member.piece
            && let Ok(accordion) = accordions.get(member.of)
        {
            let opacity = uncovered.opacity(accordion.sections[i].now());
            color.set_if_neq(TextColor(uncovered.color.with_alpha(opacity)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEIGHTS: [f32; 3] = [260.0, 420.0, 90.0];
    const SCALE: f32 = 1.5;

    fn accordion() -> Accordion {
        let mut accordion = Accordion::new(HEIGHTS.len(), SCALE);
        for (i, height) in HEIGHTS.into_iter().enumerate() {
            accordion.set_height(i, height);
        }
        accordion
    }

    /// Also if the player changes their mind halfway.
    #[test]
    fn sections_unfold_smoothly_around_the_middle_and_nothing_overlaps() {
        let mut accordion = accordion();
        for (open, frames) in [
            (Some(0), 30),
            (Some(1), 9),
            (Some(2), 5),
            (Some(1), 30),
            (None, 30),
        ] {
            accordion.open(open);
            for _ in 0..frames {
                let before = accordion.clone();
                accordion.advance(1.0 / 60.0 / UNFOLD);
                assert_eq!(accordion.down(Piece::Head(0)), -accordion.room() / 2.0);
                assert_eq!(accordion.down(Piece::Foot), accordion.room() / 2.0);
                for i in 0..HEIGHTS.len() {
                    let (head, end) = (Piece::Head(i), Piece::End(i));
                    let moved = accordion.down(head) - before.down(head);
                    assert!(moved.abs() < 90.0, "{head:?} jumps by {moved}");
                    let gap = accordion.down(end) - accordion.down(head);
                    let height = accordion.sections[i].now() * SCALE;
                    assert!((gap - height).abs() < 0.01);
                    assert_eq!(accordion.shift(end).is_hidden, height == 0.0);
                }
            }
            if frames == 30 {
                assert!(!accordion.is_moving());
                let height = open.map_or(0.0, |i| HEIGHTS[i]);
                assert!((accordion.room() - height * SCALE).abs() < 0.01);
            }
        }
    }

    #[test]
    fn a_text_is_seen_only_once_it_is_uncovered() {
        let text = Uncovered {
            from: 40.0,
            over: 24.0,
            color: Color::WHITE,
        };
        assert_eq!(
            [0.0, 40.0, 52.0, 64.0, 90.0].map(|h| text.opacity(h)),
            [0.0, 0.0, 0.5, 1.0, 1.0]
        );
    }

    /// Without anything from the game.
    #[test]
    fn members_follow_their_own_accordion() {
        let mut app = App::new();
        app.init_resource::<Time<Real>>().add_plugins(plugin);
        let world = app.world_mut();
        let mut spawn = |open| {
            let mut accordion = accordion();
            accordion.open(open);
            accordion.settle();
            let of = world.spawn(accordion).id();
            let piece = Piece::Foot;
            world.spawn(Member { of, piece }).id()
        };
        let (folded, unfolded) = (spawn(None), spawn(Some(1)));
        app.update();
        let down = |entity| app.world().get::<Shift>(entity).unwrap().down;
        assert_eq!(down(folded), 0.0);
        assert_eq!(down(unfolded), HEIGHTS[1] * SCALE / 2.0);
    }
}
