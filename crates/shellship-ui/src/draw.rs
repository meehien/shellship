//! What a window shows, as values. This crate makes them and a version of the program draws them. All can read them and
//! nothing outside can make one: every struct is `non_exhaustive` and has no public constructor, so that a version cannot
//! show an entry of its own. The enums are complete: a new kind is an error in each version that does not draw it.

use std::path::PathBuf;
use std::rc::Rc;

pub use crate::rows::{Changed, Rows};

/// Red, green, blue, and how much it covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
#[non_exhaustive]
pub struct Colour {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Colour {
    /// "#rrggbb", or "rgb(r g b / a%)", as the theme gives colours that let through.
    pub(crate) fn parse(s: &str) -> Option<Colour> {
        if let Some(c) = shellship_model::theme::Rgb::parse(s) {
            let v = |v: f32| (v * 255.0).round() as u8;
            return Some(Colour { r: v(c.0), g: v(c.1), b: v(c.2), a: 255 });
        }
        let (rgb, alpha) = s.strip_prefix("rgb(")?.strip_suffix(')')?.split_once('/')?;
        let mut c = rgb.split_whitespace().map(|v| v.parse::<u8>());
        let alpha: f32 = alpha.trim().strip_suffix('%')?.parse().ok()?;
        Some(Colour { r: c.next()?.ok()?, g: c.next()?.ok()?, b: c.next()?.ok()?, a: (alpha * 2.55).round() as u8 })
    }
}

/// Only this crate has one of these, therefore only this crate can make a value that has it. A version writes `made: _` where it
/// takes a value apart, names all other fields as well, and so cannot forget one: the compiler asks for a field that is not named,
/// and for a use of each that is. What a version leaves out on purpose is in exceptions.rs.
#[derive(Clone, Debug, PartialEq)]
pub struct Made(());

impl Made {
    pub(crate) const fn new() -> Made {
        Made(())
    }
}

/// Every struct here: all fields can be read, and only this crate can make one.
macro_rules! drawn {
    ($($(#[$doc:meta])* $name:ident { $($(#[$field_doc:meta])* $field:ident: $kind:ty),* $(,)? })*) => {$(
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name { $($(#[$field_doc])* pub $field: $kind,)* #[doc(hidden)] pub made: Made }
    )*};
}

// ---- buttons ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Tone {
    Neutral,
    Good,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum BtnKind {
    Plain,
    /// Return presses it.
    Primary,
    /// Something is lost by it. Return never presses it.
    Danger,
}

drawn! {
    Btn {
        id: String, label: String, icon: String, enabled: bool, kind: BtnKind, tip: String, on: bool,
        /// A menu opens under it.
        opens: bool,
        /// Return presses it: at most one of a window, which the definition chooses.
        usual: bool,
    }
    /// A word about a row, on a ground of its own.
    Badge { label: String, tone: Tone, tip: String }
}

// ---- panes -----------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Sort {
    None,
    Up,
    Down,
}

/// Where a text is cut that has no room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Cut {
    Middle,
    End,
}

/// Of a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Link {
    /// It is not about a server.
    None,
    Off,
    Connecting,
    On,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum ViewMode {
    List,
    Icons,
    Columns,
}

impl ViewMode {
    pub(crate) fn of(mode: &str) -> ViewMode {
        match mode {
            "icons" => ViewMode::Icons,
            "columns" => ViewMode::Columns,
            _ => ViewMode::List,
        }
    }
}

/// Of a transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Running,
    Paused,
    Done,
    Failed,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum PaneState {
    List,
    Loading,
    /// `Pane::message` says why there is no list.
    Message,
}

drawn! {
    /// `off`: its server is not connected.
    Tab { title: String, icon: String, tip: String, pinned: bool, colour: Option<Colour>, on: bool, off: bool,
        /// It has the button that closes it.
        closes: bool,
    }
    /// `sign`: something stands between it and the one before.
    Crumb { text: String, tip: String, last: bool, sign: bool }
    /// `width` 0: what the others leave.
    Column { id: String, title: String, width: f32, right: bool, mono: bool, tags: bool, sort: Sort,
        /// The picture of a line stands here.
        icon: bool,
        cut: Cut,
    }
    /// A file or a folder. A cell for each column.
    Entry {
        name: String, icon: String, cells: Vec<String>, tags: Vec<Colour>, sign: String, sign_colour: Option<Colour>, tip: String,
        header: bool, open: bool, selected: bool, current: bool, dim: bool,
    }
    Pane {
        tabs: Vec<Tab>, crumbs: Vec<Crumb>, columns: Vec<Column>, rows: Rc<Rows<Entry>>,
        active: bool,
        mode: ViewMode,
        row_height: f32, icon_size: f32, zebra: bool, status_bar: bool, name_width: f32,
        state: PaneState, message: String,
        /// For a page with the message: its picture, and all that can be done about it.
        message_icon: String, ways: Vec<Btn>,
        /// Said in the middle of a list without files.
        empty: String,
        editing: bool, path: String,
        filtering: bool, filter: String,
        /// In the view of columns: the enclosing folders, the nearest one last, and the folder that is selected.
        before: Vec<Vec<Entry>>, after: Vec<Entry>,
        /// Files are over it that it takes: all of the pane, or the folder in the row `into`.
        drop: bool, into: Option<usize>,
        /// A tab that is dragged lands before this one, or after the last one.
        landing: Option<usize>,
    }
    /// What changes in a pane with each key.
    Spot {
        status: String,
        /// Changes when `scroll_row` has to come into view.
        scroll_tick: i32, scroll_row: i32,
        /// Changes when the list has to be at its top.
        top_tick: i32,
    }
}

// ---- windows and sheets -------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum RowKind {
    Heading,
    Line,
    Switch,
    /// `choices`, and nothing else.
    Choice,
    /// `choices`, or what is typed.
    Combo,
    Number,
    Text,
    Password,
    File,
    Colour,
    Icon,
    Keys,
    Example,
    /// A text that is hidden until it is asked for.
    Secret,
    Code,
    Tick,
    Value,
    Buttons,
    Item,
    /// Boxes to tick beside a title.
    Cells,
    /// Pictures to choose from.
    Signs,
    /// A small table: `lines`, with `choices` as its heads, and the buttons for the chosen one. What is done with a line is
    /// told with its number behind the id: "select", "open", "check".
    List,
    /// `tools` that wrap like words. With `hint`, said while it is empty, they are a part of the toolbar and take the ones that
    /// are dragged to them; without it they are all that there are.
    Chips,
    Note,
}

/// What the user works in beside the main window is one of these two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum FrameKind {
    /// It behaves as every other window: it can be moved, made large, minimized and closed, and it holds nothing up.
    Window,
    /// A question or a small form that waits for an answer. It is a part of the window that asked, in its middle, and holds up
    /// that one only, which is dimmed. It has no title bar: it can't be moved, and its own buttons close it, one of which
    /// changes nothing and is pressed by Escape. macOS calls this a sheet, Windows and GNOME a dialog.
    Sheet,
}

/// What a desktop has a window of its own for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Native {
    None,
    /// A few words, and answers.
    Message,
    About,
}

/// What the lines of a table look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum LineLook {
    /// As in the list of a pane.
    Files,
    /// Long numbers, one below the name of each.
    Sums,
    /// What the field above them finds, and that field keeps the keyboard.
    Found,
}

/// How a window is drawn, each thing for itself. A version does not get to know what the window is for (design.rs), so
/// that it cannot decide any of this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
#[non_exhaustive]
pub struct Design {
    pub native: Native,
    /// The rows are as wide as a page of settings, and not as the window.
    pub page: bool,
    /// What it shows is only read, and has the whole window.
    pub read: bool,
    /// The status is a part of the title.
    pub named: bool,
    /// It has a long text, which gets all the room there is.
    pub long: bool,
    /// The fields are for names, not for paths.
    pub short_fields: bool,
    /// The status has its place also while there is none.
    pub status_room: bool,
    /// The main button is as narrow as one with a picture.
    pub narrow_buttons: bool,
    /// Return presses a button at the left that has the keyboard.
    pub left_takes_return: bool,
    pub lines: LineLook,
    /// The lines have some space around them.
    pub roomy: bool,
    /// Its picture is a warning.
    pub warns: bool,
}

/// Where a row stands. GNOME has a choice about a table in the title bar, and one about a text at the bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum RowAt {
    Body,
    Title,
    Foot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Mark {
    Usual,
    Dim,
    Problem,
}

/// In a tree: what is below a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Fold {
    None,
    Closed,
    Open,
}

drawn! {
    Cell { label: String, on: bool, part: bool, tip: String, enabled: bool }
    /// The colours of a theme.
    Look {
        accent: Colour, window: Colour, toolbar: Colour, text: Colour, secondary: Colour, list: Colour, alternate: Colour,
        inactive_selection: Colour, bars: Colour, lines: Colour, folder: Colour,
    }
    /// A row of a form.
    Row {
        id: String, kind: RowKind, title: String, help: String, value: String, hint: String, detail: String, icon: String,
        choices: Vec<String>, choice: String, on: bool, enabled: bool, changed: bool, bad: bool, warns: bool,
        unit: String,
        /// The least and the most that a number can be, and the step.
        range: (u32, u32, u32),
        colour: Option<Colour>, cells: Vec<Cell>, buttons: Vec<Btn>, badges: Vec<Badge>,
        /// The colours that each choice stands for, for a small picture of the window; two are one beside the other.
        looks: Vec<Vec<Look>>,
        /// Of `Chips`.
        tools: Vec<Tool>,
        /// So many bytes of a name are selected at first (0: all of it).
        part: usize,
        /// It is moved among the rows with the same word.
        among: String,
        mono: bool,
        /// Of the choices, when they are colours. One that covers nothing: it has none.
        colours: Vec<Colour>,
        /// The control needs the whole width: it is below the title.
        wide: bool,
        lines: Vec<Line>,
        /// Of the sign in a field for a file.
        tip: String,
        at: RowAt,
        /// Of `Cells`: these are the names of the columns, and nothing to tick.
        head: bool,
        /// Its text is only changed with its buttons.
        fixed: bool,
        /// Pressing the row is this button. Its picture is at the end of the row.
        opens: Option<Btn>,
    }
    /// A line of a table or of the log.
    Line {
        cells: Vec<String>, detail: String, icon: String, colour: Option<Colour>,
        mark: Mark,
        /// None: it has no box.
        check: Option<bool>,
        tip: String, selected: bool, current: bool, header: bool,
    }
    Side {
        title: String, detail: String, icon: String, header: bool, colour: Option<Colour>, on: bool, sign: String, tip: String,
        depth: i32, fold: Fold, pinned: bool,
        /// Of its server; `sign` is the picture for it.
        link: Link,
    }
    /// A field for a search: what it says when it is empty, and its text.
    Find { hint: String, text: String }
    Frame {
        design: Design,
        kind: FrameKind,
        /// Of a sheet: the window that it is a part of; empty: the main one.
        over: String,
        id: String, title: String, width: f32, height: f32, info: String,
        side: Option<Vec<Side>>, side_width: f32, side_tree: bool,
        /// The list at the side is a row of tabs above the rest.
        tabs: bool,
        side_find: Option<Find>, side_buttons: Vec<Btn>,
        heading: String, rows: Vec<Row>,
        /// Under the lines of a table.
        below: Vec<Row>,
        form: Form, halves: bool,
        find: Option<Find>,
        columns: Vec<Column>, lines: Rc<Rows<Line>>, line_height: f32, zebra: bool, table: bool,
        /// The lines are one text that grows.
        log: bool,
        /// Columns with titles
        heads: bool,
        /// Said in place of the lines, or of a content that is not there yet; with `icon` its first line is a name.
        empty: String,
        /// Rows with a default to go back to
        resets: bool,
        text: Option<String>, mono: bool, icon: String,
        /// A file that is shown as a picture. [`Screen::can_draw`](crate::Screen::can_draw) has said yes to it.
        picture: Option<PathBuf>,
        status: String, bad: bool, busy: bool,
        /// In the title bar, and those at both ends of the line at the bottom.
        bar: Vec<Btn>, left: Vec<Btn>, right: Vec<Btn>,
        scroll_tick: i32, scroll_line: i32,
        /// Changes when the field `focus` has to get the keyboard: a row, "find" or "side".
        focus_tick: i32, focus: String,
    }
}

// ---- the rest of the window -----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum ToolKind {
    Button,
    Search,
    Separator,
    Space,
    /// Room that grows.
    Flexible,
}

/// What a panel at the bottom shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum PanelKind {
    Jobs,
    Log,
}

/// How the rows of a form stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Form {
    /// A title at one side, what it is set to at the other.
    Rows,
    /// The titles in a column of their own, as wide as they need, and the fields beside it.
    Fields,
    /// The same, with a frame around what a heading names.
    Groups,
}

/// Where the toolbar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum ToolsAt {
    Top,
    Bottom,
    Left,
    Right,
}

impl ToolsAt {
    pub(crate) fn of(s: &str) -> ToolsAt {
        match s {
            "bottom" => ToolsAt::Bottom,
            "left" => ToolsAt::Left,
            "right" => ToolsAt::Right,
            _ => ToolsAt::Top,
        }
    }
}

/// How the two panes stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Panes {
    Side,
    Stacked,
    One,
}

impl Panes {
    pub(crate) fn now() -> Panes {
        shellship_model::settings::peek(|s| match s.panes.as_str() {
            "stacked" => Panes::Stacked,
            "one" => Panes::One,
            _ => Panes::Side,
        })
    }
}

drawn! {
    Tool {
        id: String, label: String, icon: String, tip: String, shown: bool, on: bool, enabled: bool,
        /// It stays pressed while what it does is on.
        switches: bool,
        /// It opens a menu.
        opens: bool,
        kind: ToolKind, place: String,
    }
    /// The menu bar and the toolbar.
    Bars {
        /// The bar is where the title of the window would be.
        blend: bool,
        menu_bar: bool, menu_titles: Vec<String>,
        tools: bool, tools_at: ToolsAt,
        tools_start: Vec<Tool>, tools_center: Vec<Tool>, tools_end: Vec<Tool>,
        /// Texts are below the pictures, and pictures are shown at all.
        tools_under: bool, tools_pictures: bool,
        /// The button with every menu, the last thing on the bar that has it.
        menu: Option<Tool>,
        /// The text of the search field: what the list in front is narrowed to.
        narrowed: String,
    }
    /// A line of the sidebar. `tint`: of its picture, `colour`: of the spot in its place, `aside`: at its end.
    Place {
        title: String, detail: String, aside: String, icon: String, header: bool, colour: Option<Colour>, tint: Option<Colour>,
        on: bool, link: Link,
    }
    /// A transfer. `bar`: `fraction` of it is done; `busy`: nobody knows how much.
    /// `route`: where it goes, for a line of its own below the title.
    Job {
        title: String, route: String, icon: String, status: String, stage: Stage,
        fraction: f32, busy: bool, bar: bool, bad: bool, buttons: Vec<Btn>,
    }
    Panel { title: String, closes: bool, kind: PanelKind }
    /// What happens when all transfers are done, as a choice.
    Then { label: String, choices: Vec<String>, chosen: usize, tip: String }
    /// The panel at the bottom.
    Bottom {
        panels: Vec<Panel>, panel: usize, panel_buttons: Vec<Btn>,
        /// Before the buttons. None: one of them opens a menu for it.
        then: Option<Then>,
        jobs: Vec<Job>, log: Rc<Rows<Line>>, panel_empty: String,
        /// How many transfers there are of each kind, and how they are done.
        about: String, foot: String,
        /// Changes when the end of the log has to come into view.
        log_tick: i32,
    }
    /// The transfers, at the right end of the status bar of pane `at`: how many there are and, while some run, how far all of
    /// them are together. `busy`: they run, and `part` is None while nobody knows how much there is.
    Summary {
        at: usize, summary: String, part: Option<f32>, busy: bool,
        /// Opens the list of the transfers, and the one of what is kept in sync (`bad`: something is wrong there). Both are
        /// pressed with [`user::run`](crate::user::run).
        jobs: Btn, saved: Option<Btn>, bad: bool,
    }
    Layout {
        sidebar: bool, sidebar_width: f32,
        panes: Panes, active: usize,
        /// Of the first pane
        share: f32,
        bottom: bool, bottom_height: f32,
    }
    /// What is dragged, beside the pointer.
    Drag { drag_text: String, drag_x: f32, drag_y: f32 }
    /// The colours and sizes of everything.
    Theme {
        dark: bool,
        window: Option<Colour>, text: Option<Colour>, list: Option<Colour>, toolbar: Option<Colour>, sidebar: Option<Colour>,
        popover: Option<Colour>, card: Option<Colour>, accent: Option<Colour>, accent_text: Option<Colour>, on_accent: Option<Colour>,
        border: Option<Colour>, zebra: Option<Colour>, secondary: Option<Colour>, faint: Option<Colour>, bar: Option<Colour>,
        line: Option<Colour>, other_selection: Option<Colour>, icon: Option<Colour>, hover: Option<Colour>, tint: Option<Colour>,
        tint_strong: Option<Colour>, tab: Option<Colour>, panel: Option<Colour>, trough: Option<Colour>, folder: Option<Colour>,
        font: f32, small: f32,
        /// Of the text in the lists: so many times the font
        list_text: f32,
        mono: String,
        wide_tabs: bool, tab_bar: bool, tab_tint: bool,
        /// The pictures of the toolbar are the desktop's own.
        desktop_icons: bool,
    }
}

// ---- how one begins -------------------------------------------------------------------------------------

impl Btn {
    pub(crate) fn blank() -> Btn {
        Btn { id: String::new(), label: String::new(), icon: String::new(), enabled: true, kind: BtnKind::Plain, tip: String::new(), on: false, opens: false, usual: false, made: Made::new() }
    }
}

impl Column {
    pub(crate) fn blank() -> Column {
        Column { id: String::new(), title: String::new(), width: 0.0, right: false, mono: false, tags: false, sort: Sort::None, icon: false, cut: Cut::End, made: Made::new() }
    }
}

impl Entry {
    pub(crate) fn blank() -> Entry {
        Entry {
            name: String::new(),
            icon: String::new(),
            cells: Vec::new(),
            tags: Vec::new(),
            sign: String::new(),
            sign_colour: None,
            tip: String::new(),
            header: false,
            open: false,
            selected: false,
            current: false,
            dim: false,
            made: Made::new(),
        }
    }
}

impl Line {
    pub(crate) fn blank() -> Line {
        Line { cells: Vec::new(), detail: String::new(), icon: String::new(), colour: None, mark: Mark::Usual, check: None, tip: String::new(), selected: false, current: false, header: false, made: Made::new() }
    }
}

impl Side {
    pub(crate) fn blank() -> Side {
        Side { title: String::new(), detail: String::new(), icon: String::new(), header: false, colour: None, on: false, sign: String::new(), tip: String::new(), depth: 0, fold: Fold::None, pinned: false, link: Link::None, made: Made::new() }
    }
}

impl Tool {
    pub(crate) fn blank() -> Tool {
        Tool { id: String::new(), label: String::new(), icon: String::new(), tip: String::new(), shown: false, on: false, enabled: false, switches: false, opens: false, kind: ToolKind::Button, place: String::new(), made: Made::new() }
    }
}

impl Place {
    pub(crate) fn blank() -> Place {
        Place { title: String::new(), detail: String::new(), aside: String::new(), icon: String::new(), header: false, colour: None, tint: None, on: false, link: Link::None, made: Made::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(Colour::parse("#102030"), Some(Colour { r: 16, g: 32, b: 48, a: 255 }));
        assert_eq!(Colour::parse("rgb(222 222 222 / 10%)"), Some(Colour { r: 222, g: 222, b: 222, a: 26 }));
        assert_eq!(Colour::parse(""), None);
    }
}
