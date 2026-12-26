//! What each window is for, and what follows from it: where it opens, and how it is drawn. A version gets only what follows
//! (`draw::Design` and the buttons in their places). What it is for stays here, so that no version can decide by it.

use crate::exceptions::Exception;
use crate::draw::{Btn, Design, Form, LineLook, Native, RowKind};
use crate::sheet::{Sheet, View};

/// What a window is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stand {
    /// Something to look at or to set: it is only closed.
    Page,
    /// The same, and it is only read, e.g. the facts about a file.
    Reader,
    /// Drawn as a page, and gone after one answer: where to connect to, or an icon.
    Choice,
    /// Something is done with what is filled in.
    Task,
    /// The same, with settings only.
    Form,
    /// A few words, and answers.
    Question,
    /// A field, and what it finds.
    Palette,
    /// Something to choose, at the button that asks for it.
    Popover,
    /// The program about itself.
    About,
}

impl Stand {
    /// Where a window of this kind is. This is the only place that says it: a window can choose its kind, and nothing else.
    /// What is looked at, set or worked with has a window of its own, and the main one stays in use beside it. What has to
    /// be answered first, or is gone after one choice, is inside the window that asks.
    pub(crate) const fn is_beside(self) -> bool {
        match self {
            Stand::Page | Stand::Reader | Stand::Task => true,
            Stand::Choice | Stand::Form | Stand::Question | Stand::Palette | Stand::Popover | Stand::About => false,
        }
    }
}

/// The kind of a window. `icon`: of the question that is about the program.
pub(crate) fn stand(sheet: &dyn Sheet, icon: &str) -> Stand {
    if let Some(own) = sheet.stand() {
        return own;
    }
    match sheet.size() {
        "quick-open" => Stand::Palette,
        // GTK opens it at its button.
        "icons" => Exception::IconsAtButton.or(Stand::Popover, Stand::Choice),
        "answer" if icon == "shellship" => Stand::About,
        "answer" => Stand::Question,
        "form" => Stand::Form,
        // GTK: its groups are as wide as those of the settings.
        "command" => Exception::WideCommandForm.or(Stand::Form, Stand::Task),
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
    /// How a window of this kind is drawn. `beside`: in a window of its own. `fits`: it is as high as what is in it.
    pub(crate) fn design(self, v: &View, beside: bool, fits: bool) -> Design {
        let (table, fields) = (!v.columns.is_empty(), v.rows.iter().any(|r| r.kind != RowKind::Code));
        let named = self == Stand::Reader;
        let native = match self {
            Stand::About => Native::About,
            // The message box of Qt has no fields.
            Stand::Question if Exception::QuestionsWithFields.here() || !fields => Native::Message,
            Stand::Popover => Native::Popover,
            _ => Native::None,
        };
        let lines = match self {
            Stand::Palette => LineLook::Found,
            _ if v.columns.first().is_some_and(|c| c.mono) => LineLook::Sums,
            _ => LineLook::Files,
        };
        Design {
            native,
            title_bar: self != Stand::Palette,
            page: self != Stand::Task && !table && !v.halves && !is_text(v),
            read: named || beside && is_text(v),
            named,
            long: v.text.is_some() && (v.mono || named),
            short_fields: named,
            status_room: self == Stand::Question && v.form == Some(Form::Fields),
            narrow_buttons: matches!(self, Stand::Form | Stand::Reader) || matches!(self, Stand::Page | Stand::Choice) && fits && !table,
            left_takes_return: named,
            lines,
            roomy: matches!(self, Stand::Task | Stand::Palette),
        }
    }

    /// What is done is at the bottom right in all versions, and what else there is at the bottom left.
    pub(crate) fn buttons(self, v: &mut View, beside: bool) -> Buttons {
        let (left, mut right) = (std::mem::take(&mut v.left), std::mem::take(&mut v.right));
        if !Exception::NoCloseButton.here() {
            return Buttons { bar: Vec::new(), left, right };
        }
        match self {
            // The one at which it opens closes it.
            Stand::Popover => return Buttons { right: left, ..Buttons::default() },
            Stand::Question => return Buttons { right, ..Buttons::default() },
            Stand::Palette | Stand::About => return Buttons::default(),
            Stand::Page | Stand::Choice | Stand::Reader | Stand::Task | Stand::Form => {}
        }
        // GNOME: the title bar has the button that closes a window.
        right.retain(|b| !["close", "cancel"].contains(&b.id.as_str()));
        // Above a long text there are only signs.
        if beside && is_text(v) { Buttons { bar: left, left: Vec::new(), right } } else { Buttons { bar: Vec::new(), left, right } }
    }
}
