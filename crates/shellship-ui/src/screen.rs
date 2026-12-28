//! What a version of the program has to be able to do: draw the values of [`draw`](crate::draw) with the elements of its
//! toolkit. What it does with them, and when, is decided in this crate.

use std::path::Path;
use std::rc::Rc;

use crate::draw::{Bars, Bottom, Drag, Layout, Pane, Place, Frame, Spot, Summary, Theme};
use crate::menu::MenuRequest;

/// The sizes of the elements of a toolkit, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// Of a usual letter and a line of the font.
    pub character: f32,
    pub line: f32,
    /// Of the average letter: the widths of columns are counted in it.
    pub letter: f32,
    /// The usual distance between two things.
    pub unit: f32,
    /// The bar beside a list that is longer than its place, where it takes room from the list.
    pub bar: f32,
    /// The titles of the columns.
    pub head: f32,
    /// Beside the text in a cell, and beside a name with its picture.
    pub cell: f32,
    pub name: f32,
    /// A tag's dot with the space after it.
    pub dot: f32,
    /// A picture with its name in the view of icons.
    pub tile: f32,
    /// The part of the window at its top that a sheet leaves free.
    pub title: f32,
}

/// The fonts of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListText {
    Cell,
    Mono,
    /// Of a column, with the arrow of the one that is sorted by.
    Title,
}

/// The window. Each method is called only when that part has changed, after [`redraw`](Screen::redraw) has asked for it.
pub trait Screen {
    fn layout(&self, l: &Layout);
    /// Pane 0 is the left or upper one.
    fn pane(&self, n: usize, p: &Pane, s: &Spot);
    fn tools(&self, b: &Bars);
    /// The sidebar, while it is shown.
    fn places(&self, all: &[Place]);
    /// The panel at the bottom, while it is shown.
    fn bottom(&self, b: &Bottom);
    /// In the status bar of the pane that it names. After that pane.
    fn summary(&self, s: &Summary);
    /// The windows and sheets, the last one on top. A sheet holds up the one that it is a part of.
    fn frames(&self, all: &[Rc<Frame>]);
    fn theme(&self, t: &Theme);
    /// The title of the window.
    fn caption(&self, text: &str);
    /// A short message; "" when its time is over.
    fn toast(&self, text: &str);
    /// The list of the active pane gets the keyboard.
    fn focus(&self);
    /// What is dragged is here now, or nothing is.
    fn drag(&self, d: Option<&Drag>);
    /// The row of the list in pane `p` at a place of the window. None: beside the rows.
    fn row_at(&self, p: usize, at: (f32, f32)) -> Option<usize>;
    /// Left, top, width and height of a tab in the window. None: the toolkit finds the place for one that is dragged itself.
    fn tab_place(&self, _p: usize, _tab: usize) -> Option<(f32, f32, f32, f32)> {
        None
    }

    /// Open a menu in the place of one that is open.
    fn menu(&self, m: MenuRequest);
    fn close_menus(&self);
    /// The first menu of the menu bar, with the keyboard.
    fn open_menu_bar(&self);

    /// Something has changed: call [`render`](crate::render) once when the event is over.
    fn redraw(&self);
    /// `text` has ended while the user is in another program: the taskbar, the Dock or a notice of the desktop says so.
    fn attention(&self, text: &str);
    /// End the loop. Everything is stored.
    fn quit(&self);

    fn metrics(&self) -> Metrics;
    /// The width and height of the window.
    fn room(&self) -> (f32, f32);
    /// How wide a text of a list is.
    fn text_width(&self, text: &str, of: ListText) -> f32;
    /// The width and height that a frame can have.
    fn frame_room(&self) -> (f32, f32) {
        let (w, h) = self.room();
        (w, h - self.metrics().title)
    }
    /// There can be more windows than this one.
    fn has_windows(&self) -> bool {
        true
    }
    /// Where the two panes are in it: x, y, width and height.
    fn area(&self) -> (f32, f32, f32, f32);
    fn is_maximized(&self) -> bool;
    /// The menus are where macOS has them.
    fn is_mac(&self) -> bool;
    /// It can show this file as a picture.
    fn can_draw(&self, file: &Path) -> bool;
}
