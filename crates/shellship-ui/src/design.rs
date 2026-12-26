//! What each window is for, and what follows from it: if it is a window, and how it is drawn. A version gets only what follows
//! (`draw::Design` and the buttons in their places). What it is for stays here, so that no version can decide by it.

use crate::app::app;
use crate::exceptions::Exception;
use crate::draw::{self, Btn, Design, Form, FrameKind, LineLook, Native, RowAt, RowKind};
use crate::frame::{Frame, View};

/// What a window is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand {
    /// Something to look at or to set: it is only closed.
    Page,
    /// The same, and it is only read, e.g. the facts about a file.
    Reader,
    /// Something is done with what is filled in.
    Task,
    /// The same, with settings only.
    Form,
    /// A few words, and answers.
    Question,
    /// A field, and what it finds.
    Palette,
    /// The program about itself.
    About,
}

impl Stand {
    /// What has to be answered or filled in first is a sheet, and everything else a window. This is the only place that says it.
    pub(crate) const fn kind(self) -> FrameKind {
        match self {
            Stand::Page | Stand::Reader | Stand::Task | Stand::Palette | Stand::About => FrameKind::Window,
            Stand::Form | Stand::Question => FrameKind::Sheet,
        }
    }
}

/// The kind of a window.
pub(crate) fn stand(frame: &dyn Frame) -> Stand {
    if let Some(own) = frame.stand() {
        return own;
    }
    match frame.size() {
        "quick-open" => Stand::Palette,
        "answer" => Stand::Question,
        "form" | "command" => Stand::Form,
        "tool-form" | "tool-list" | "sync" | "saved" => Stand::Task,
        "preview" | "errors" | "checksums" | "checksums-two" | "info" | "shortcuts" | "server" => Stand::Reader,
        _ => Stand::Page,
    }
}

/// The buttons of a window, each in its place.
#[derive(Default)]
pub(crate) struct Buttons {
    pub bar: Vec<Btn>,
    pub left: Vec<Btn>,
    pub right: Vec<Btn>,
}

/// It has one long text.
fn is_text(v: &View) -> bool {
    v.log || v.text.is_some()
}

impl Stand {
    /// How it is drawn. `fits`: it is as high as what is in it.
    pub(crate) fn design(self, v: &View, kind: FrameKind, fits: bool) -> Design {
        let window = kind == FrameKind::Window;
        let (table, fields) = (!v.columns.is_empty(), v.rows.iter().any(|r| r.kind != RowKind::Code));
        let named = self == Stand::Reader;
        let native = match self {
            Stand::About => Native::About,
            // The message box of Qt has no fields.
            // One that holds nothing up is a window as the others; that of Qt has its name and its picture anyway.
            Stand::Question if if Exception::QuestionsWithFields.here() { !window } else { !fields } => Native::Message,
            _ => Native::None,
        };
        let lines = match self {
            Stand::Palette => LineLook::Found,
            _ if v.columns.first().is_some_and(|c| c.mono) => LineLook::Sums,
            _ => LineLook::Files,
        };
        Design {
            native,
            page: self != Stand::Task && !table && !v.halves && !is_text(v),
            read: named || window && is_text(v),
            named,
            long: v.text.is_some() && (v.mono || named),
            short_fields: named,
            status_room: self == Stand::Question && v.form == Some(Form::Fields),
            narrow_buttons: matches!(self, Stand::Form | Stand::Reader) || self == Stand::Page && fits && !table,
            left_takes_return: named,
            lines,
            roomy: matches!(self, Stand::Task | Stand::Palette),
            warns: v.icon == "warning",
        }
    }

    /// GNOME has a choice about a table in the title bar, and one about a text at the bottom.
    pub(crate) fn place(self, r: &draw::Row, table: bool, text: bool) -> RowAt {
        match r.kind {
            RowKind::Choice if !Exception::ChoicesInBars.here() => RowAt::Body,
            RowKind::Choice if table && r.title.is_empty() => RowAt::Title,
            RowKind::Choice if text => RowAt::Foot,
            _ => RowAt::Body,
        }
    }

    /// What is done is at the bottom right in all versions, and what else there is at the bottom left.
    pub(crate) fn buttons(self, v: &mut View, kind: FrameKind) -> Buttons {
        let window = kind == FrameKind::Window;
        let (left, mut right) = (std::mem::take(&mut v.left), std::mem::take(&mut v.right));
        // They begin with what changes nothing.
        if Exception::ActionFirst.each(false, true, !app().screen().is_mac()) {
            right.reverse();
        }
        if !Exception::NoCloseButton.here() {
            return Buttons { bar: Vec::new(), left, right };
        }
        match self {
            Stand::About => return Buttons::default(),
            Stand::Question if !window => return Buttons { right, ..Buttons::default() },
            Stand::Page | Stand::Reader | Stand::Task | Stand::Form | Stand::Question | Stand::Palette => {}
        }
        // GNOME: the title bar has the button that closes a window. A sheet has none.
        right.retain(|b| !window || !["close", "cancel"].contains(&b.id.as_str()));
        // Above a long text there are only signs.
        if window && is_text(v) { Buttons { bar: left, left: Vec::new(), right } } else { Buttons { bar: Vec::new(), left, right } }
    }
}
