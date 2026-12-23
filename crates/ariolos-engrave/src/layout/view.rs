//! A read-only view of one system's placed notes, for the stages that draw around them
//! ([`super::slurs`], [`super::tuplets`], [`super::lyrics`], [`super::marks`]), in that order:
//! each sees what the ones before it drew.
//!
//! Coordinates are staff coordinates: x from the system's left end, y in staff spaces down
//! from the top line of the item's own staff (the staves are stacked only afterwards, from the
//! skylines of everything drawn, so marks push staves apart instead of colliding).

use crate::ir::Event;
use crate::scene::{Item, Role};

use super::columns::NoteLayout;
use super::system::Context;

/// Where a measure landed in the system.
#[derive(Debug, Clone)]
pub struct MeasurePlace {
    pub measure: usize,
    /// x of the body's start (after the bar line and any changes).
    pub start: f32,
    /// x of each rhythmic column ([`super::columns::MeasureColumns::columns`]).
    pub cols: Vec<f32>,
    /// x of the body's end.
    pub end: f32,
    /// x of the bar line's left edge.
    pub bar_x: f32,
}

/// A note, chord or rest as placed: its column x plus the layout relative to that column.
#[derive(Debug, Clone, Copy)]
pub struct PlacedNote<'a> {
    pub measure: usize,
    pub voice: usize,
    pub event: usize,
    pub staff: usize,
    /// x of the note's column; the layout's x values are relative to it.
    pub x: f32,
    pub note: &'a NoteLayout,
    pub element: Option<u32>,
}

pub struct SystemView<'a> {
    pub ctx: &'a Context<'a>,
    pub first: usize,
    pub last: usize,
    /// The top staff the system shows ([`Context::top`]): where tempo, rehearsal marks and
    /// voltas go.
    pub top: usize,
    /// The bottom staff the system shows ([`Context::bottom`]): where `\jump` and `\fine` go.
    pub bottom: usize,
    pub measures: &'a [MeasurePlace],
    /// Every note and rest of the system (whole-bar rests excepted), by measure and column.
    pub notes: &'a [PlacedNote<'a>],
    /// Where curves that continue from the previous line start, and where curves that continue
    /// on the next line end.
    pub line_start: f32,
    pub line_end: f32,
    /// Right end of the staff lines.
    pub width: f32,
    /// Everything drawn so far, per staff, in staff coordinates.
    pub drawn: &'a [Vec<Item>],
}

impl<'a> SystemView<'a> {
    pub fn note(&self, measure: usize, voice: usize, event: usize) -> Option<&PlacedNote<'a>> {
        // System notes are ordered by measure, then rhythmic column.
        let first = self.notes.partition_point(|n| n.measure < measure);
        self.notes[first..].iter().take_while(|n| n.measure == measure).find(|n| n.voice == voice && n.event == event)
    }

    /// The IR event behind a placed note.
    pub fn event(&self, n: &PlacedNote) -> &'a Event {
        &self.ctx.piece.measures[n.measure].voices[n.voice].events[n.event]
    }

    pub fn measure(&self, measure: usize) -> Option<&MeasurePlace> {
        self.measures.get(measure.checked_sub(self.first)?)
    }

    /// Items of one staff drawn so far with a given role.
    pub fn drawn_with(&self, staff: usize, role: Role) -> impl Iterator<Item = &'a Item> {
        self.drawn.get(staff).into_iter().flatten().filter(move |i| i.role == role)
    }
}
