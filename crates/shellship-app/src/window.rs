//! The window: what shellship-ui says is given to the parts that draw it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use shellship_ui::draw::{self, Panes};
use shellship_ui::menu::MenuRequest;
use shellship_ui::screen::ListText;
use shellship_ui::user::{self, Held};
use shellship_ui::{Metrics, Screen, look};

use crate::bars::Bars;
use crate::bottom::{Panel, Summed};
use crate::menu::Menus;
use crate::pane::{self, Pane};
use crate::frame::Frames;
use crate::side::Side;
use crate::{layout, theme};

pub struct Window {
    pub win: adw::ApplicationWindow,
    /// All of it but the bars. The menus and what is dragged are over it.
    over: gtk::Overlay,
    toasts: adw::ToastOverlay,
    toast: RefCell<Option<adw::Toast>>,
    ghost: gtk::Label,
    menus: Rc<Menus>,
    pub bars: Bars,
    side: Side,
    main: gtk::Paned,
    split: gtk::Paned,
    panes: [Rc<Pane>; 2],
    panel: Panel,
    summed: Summed,
    frames: Rc<Frames>,
    actions: RefCell<HashMap<String, gio::SimpleAction>>,
    share: Cell<f32>,
    /// The parts are given their places: nobody has moved a divider.
    placing: Cell<bool>,
    /// Something is drawn when this event is over.
    due: Cell<bool>,
}

thread_local! {
    static WINDOW: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
}

/// It exists from its first use to the end of the program.
pub fn window() -> Rc<Window> {
    there().expect("the window")
}

pub fn there() -> Option<Rc<Window>> {
    WINDOW.with_borrow(Clone::clone)
}

impl Window {
    pub fn start(app: &adw::Application) -> Rc<Window> {
        let ((width, height), big) = look::window();
        // The least size, which a window with breakpoints needs.
        let win = adw::ApplicationWindow::builder().application(app).default_width(width).default_height(height).maximized(big).width_request(layout::chars(look::LEAST.0)).height_request(layout::lines(look::LEAST.1)).build();
        let menus: Rc<Menus> = Rc::default();
        let bars = Bars::new(&menus);
        let side = Side::new();
        let panes = [0, 1].map(|n| Pane::new(n, &menus));
        let split = gtk::Paned::builder().start_child(&panes[0].widget).end_child(&panes[1].widget).css_classes(["shellship-panes"]).build();
        let main = gtk::Paned::builder().start_child(&side.widget).end_child(&split).resize_start_child(false).shrink_start_child(false).vexpand(true).css_classes(["shellship-main"]).build();
        let (panel, summed) = (Panel::new(), Summed::new());
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&main);
        body.append(&panel.widget);
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&body));
        toasts.set_hexpand(true);
        let edges = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        edges.append(&bars.left);
        edges.append(&toasts);
        edges.append(&bars.right);
        let ghost = gtk::Label::builder().halign(gtk::Align::Start).valign(gtk::Align::Start).can_target(false).visible(false).css_classes(["shellship-dragged"]).build();
        let over = gtk::Overlay::builder().child(&edges).build();
        over.add_overlay(&ghost);
        let all = adw::ToolbarView::builder().content(&over).build();
        all.add_top_bar(&bars.top);
        all.add_bottom_bar(&bars.bottom);
        win.set_content(Some(&all));
        let frames = Frames::new(&win, &menus);
        let w = Rc::new(Window {
            win,
            over,
            toasts,
            toast: RefCell::default(),
            ghost,
            menus,
            bars,
            side,
            main,
            split,
            panes,
            panel,
            summed,
            frames,
            actions: RefCell::default(),
            share: Cell::new(0.5),
            placing: Cell::default(),
            due: Cell::default(),
        });
        WINDOW.set(Some(w.clone()));
        w.dividers();
        hear_keys(&w.win);
        w.win.connect_is_active_notify(|w| if w.is_active() { user::front("") });
        w.win.connect_close_request(|_| {
            user::quit();
            glib::Propagation::Stop
        });
        w
    }

    /// This one, or the one beside it that has the keyboard.
    pub fn in_front(&self) -> gtk::Window {
        self.frames.top().and_then(|w| w.root()).and_downcast().unwrap_or_else(|| self.win.clone().upcast())
    }

    /// What the user does with the dividers. GTK moves them, and shellship-ui says where they may be.
    fn dividers(&self) {
        let last = Cell::new(0);
        self.split.connect_max_position_notify(|_| window().place_split());
        self.split.connect_position_notify(move |p| {
            let w = window();
            // It moves with the size of the window too.
            let (most, was) = (p.max_position(), last.replace(p.max_position()));
            if w.placing.get() || most != was || most == 0 {
                return;
            }
            user::split(0.0, true);
            user::split(p.position() as f32 - w.share.get() * most as f32, false);
        });
        self.main.connect_position_notify(|p| {
            if !window().placing.get() && p.start_child().is_some_and(|c| c.is_visible()) {
                let was = window().side.widget.width();
                user::sidebar_width(0.0, true);
                user::sidebar_width((p.position() - was) as f32, false);
            }
        });
        let click = gtk::GestureClick::new();
        click.connect_pressed(|g, times, x, y| {
            let Some(p) = g.widget().and_downcast::<gtk::Paned>() else { return };
            let at = if p.orientation() == gtk::Orientation::Vertical { y } else { x };
            if times == 2 && (at - f64::from(p.position())).abs() <= 6.0 {
                user::split_reset();
            }
        });
        self.split.add_controller(click);
    }

    fn place_split(&self) {
        let to = (self.split.max_position() as f32 * self.share.get()) as i32;
        if self.split.max_position() > 0 && self.split.position() != to {
            self.placing.set(true);
            self.split.set_position(to);
            self.placing.set(false);
        }
    }

    /// The actions as the desktop and the menu of the program see them, with what they are now.
    fn actions(&self) {
        let mut there = self.actions.borrow_mut();
        for a in shellship_ui::actions() {
            let (name, choice) = a.id.split_once("::").map_or((a.id, None), |(n, c)| (n, Some(c)));
            let action = there.entry(name.into()).or_insert_with(|| {
                let made = match (choice, a.on) {
                    (Some(_), _) => gio::SimpleAction::new_stateful(name, Some(glib::VariantTy::STRING), &"".to_variant()),
                    (None, Some(on)) => gio::SimpleAction::new_stateful(name, None, &on.to_variant()),
                    (None, None) => gio::SimpleAction::new(name, None),
                };
                let id = name.to_string();
                made.connect_activate(move |_, choice| match choice.and_then(|c| c.str()) {
                    Some(c) => user::run(&format!("{id}::{c}")),
                    None => user::run(&id),
                });
                self.win.add_action(&made);
                made
            });
            match (choice, a.on) {
                (Some(c), Some(true)) => action.set_state(&c.to_variant()),
                (None, Some(on)) => action.set_state(&on.to_variant()),
                _ => {}
            }
            if choice.is_none() {
                action.set_enabled(a.enabled);
            }
        }
    }

    fn draw(&self) {
        self.due.set(false);
        shellship_ui::render();
        self.actions();
    }
}

/// The shortcuts of a window. An open menu and what GTK has in it have the keys before.
pub fn hear_keys(win: &(impl IsA<gtk::Window> + IsA<gtk::Widget>)) {
    let give = |phase, to: fn(Option<&str>, Held) -> bool| {
        let keys = gtk::EventControllerKey::builder().propagation_phase(phase).build();
        keys.connect_key_pressed(move |c, key, _, held| {
            let focus = c.widget().and_then(|w| w.root()).and_then(|r| r.focus());
            if let (Some(w), gtk::PropagationPhase::Bubble) = (there(), phase) {
                w.frames.flush();
            }
            if focus.is_some_and(|f| f.ancestor(gtk::Popover::static_type()).is_some()) || !to(name(key).as_deref(), held_in(held)) {
                return glib::Propagation::Proceed;
            }
            glib::Propagation::Stop
        });
        win.add_controller(keys);
    };
    give(gtk::PropagationPhase::Capture, user::key_first);
    give(gtk::PropagationPhase::Bubble, user::key_beside);
}

/// A key for the list that has the keyboard. False: GTK may use it.
pub fn key(key: gdk::Key, held: gdk::ModifierType) -> bool {
    user::key(name(key).as_deref(), held_in(held))
}

/// The names that the shortcuts have. None: only a modifier, or nothing that is known.
pub fn name(key: gdk::Key) -> Option<String> {
    use gdk::Key;
    let name = match key {
        Key::Escape => "Escape",
        Key::Return | Key::KP_Enter | Key::ISO_Enter => "Return",
        Key::Tab | Key::KP_Tab => "Tab",
        Key::ISO_Left_Tab => "Backtab",
        Key::BackSpace => "Backspace",
        Key::Delete | Key::KP_Delete => "Del",
        Key::Insert | Key::KP_Insert => "Insert",
        Key::Home | Key::KP_Home => "Home",
        Key::End | Key::KP_End => "End",
        Key::Page_Up | Key::KP_Page_Up => "PgUp",
        Key::Page_Down | Key::KP_Page_Down => "PgDown",
        Key::Up | Key::KP_Up => "Up",
        Key::Down | Key::KP_Down => "Down",
        Key::Left | Key::KP_Left => "Left",
        Key::Right | Key::KP_Right => "Right",
        Key::space | Key::KP_Space => "Space",
        Key::Menu => "Menu",
        Key::Pause => "Pause",
        _ => {
            let own = key.name().filter(|n| n.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok()));
            return own.map(Into::into).or_else(|| key.to_unicode().filter(|c| !c.is_control()).map(String::from));
        }
    };
    Some(name.into())
}

/// The keys that are held, for something that GTK tells without them.
pub fn held_now(w: &impl IsA<gtk::Widget>) -> Held {
    let keys = w.as_ref().display().default_seat().and_then(|s| s.keyboard());
    held_in(keys.map_or(gdk::ModifierType::empty(), |k| k.modifier_state()))
}

pub fn held_in(held: gdk::ModifierType) -> Held {
    let has = |m| held.contains(m);
    Held { ctrl: has(gdk::ModifierType::CONTROL_MASK), alt: has(gdk::ModifierType::ALT_MASK), shift: has(gdk::ModifierType::SHIFT_MASK), meta: has(gdk::ModifierType::SUPER_MASK) || has(gdk::ModifierType::META_MASK) }
}

impl Screen for Window {
    fn layout(&self, l: &draw::Layout) {
        let draw::Layout { sidebar, sidebar_width, panes, active, share, bottom, bottom_height, made: _ } = l;
        self.placing.set(true);
        self.side.widget.set_visible(*sidebar);
        self.main.set_position(*sidebar_width as i32);
        self.split.set_orientation(if *panes == Panes::Stacked { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal });
        for (n, p) in self.panes.iter().enumerate() {
            p.widget.set_visible(*panes != Panes::One || n == *active);
        }
        self.placing.set(false);
        self.share.set(*share);
        self.place_split();
        self.panel.place(*bottom, *bottom_height);
        self.summed.list_open(*bottom);
    }
    fn pane(&self, n: usize, p: &draw::Pane, s: &draw::Spot) {
        self.panes[n].show(p, s);
    }
    fn tools(&self, b: &draw::Bars) {
        self.bars.show(b);
    }
    fn places(&self, all: &[draw::Place]) {
        self.side.show(all);
    }
    fn bottom(&self, b: &draw::Bottom) {
        self.panel.show(b);
    }
    fn summary(&self, s: &draw::Summary) {
        let at = self.summed.show(s);
        self.panes[at.min(1)].take_summary(&self.summed.widget);
    }
    fn frames(&self, all: &[Rc<draw::Frame>]) {
        self.frames.show(all);
    }
    fn theme(&self, t: &draw::Theme) {
        theme::apply(t);
        for p in &self.panes {
            p.colours();
        }
    }
    fn caption(&self, text: &str) {
        self.win.set_title(Some(text));
    }

    /// shellship-ui says when its time is over.
    fn toast(&self, text: &str) {
        if let Some(t) = self.toast.take() {
            t.dismiss();
        }
        if text.is_empty() {
            return;
        }
        // libadwaita's own title would cut a long reason off.
        let words = gtk::Label::builder().label(text).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).xalign(0.0).css_classes(["heading"]).build();
        let press = gtk::GestureClick::new();
        press.connect_released(|_, _, _, _| user::toast());
        words.add_controller(press);
        let t = adw::Toast::builder().custom_title(&words).timeout(0).build();
        self.frames.toasts().unwrap_or_else(|| self.toasts.clone()).add_toast(t.clone());
        self.toast.replace(Some(t));
    }
    fn focus(&self) {
        if let Some(p) = self.panes.iter().find(|p| p.is_active()) {
            p.focus();
        }
    }
    fn drag(&self, d: Option<&draw::Drag>) {
        self.ghost.set_visible(d.is_some());
        if let Some(draw::Drag { drag_text, drag_x, drag_y, made: _ }) = d {
            let (_, top, ..) = place(&self.over, &self.win);
            self.ghost.set_label(drag_text);
            self.ghost.set_margin_start((*drag_x as i32 + layout::units(2)).max(0));
            self.ghost.set_margin_top((*drag_y - top) as i32 + layout::units(2));
        }
    }

    fn row_at(&self, p: usize, at: (f32, f32)) -> Option<usize> {
        self.panes[p].row_at(at)
    }

    fn menu(&self, m: MenuRequest) {
        self.menus.open(&m, &self.frames.top().unwrap_or_else(|| self.over.clone().upcast()));
    }
    fn close_menus(&self) {
        self.menus.close();
    }
    fn open_menu_bar(&self) {
        self.bars.open_menu();
    }

    /// Everything that one event changes is drawn once, before the next picture.
    fn redraw(&self) {
        if !self.due.replace(true) {
            glib::source::idle_add_local_full(glib::Priority::HIGH_IDLE, || {
                window().draw();
                glib::ControlFlow::Break
            });
        }
    }
    fn attention(&self, text: &str) {
        if let Some(app) = self.win.application().filter(|_| !self.win.is_active()) {
            let n = gio::Notification::new(&glib::application_name().unwrap_or_default());
            n.set_body(Some(text));
            app.send_notification(Some("transfers"), &n);
        }
    }
    fn quit(&self) {
        self.win.destroy();
        WINDOW.take();
    }

    fn metrics(&self) -> Metrics {
        let (character, line) = layout::measure();
        Metrics { character: character as f32, letter: character as f32, line: line as f32, unit: layout::units(1) as f32, bar: 0.0, head: 0.0, cell: 20.0, name: (20 + pane::PICTURE + layout::units(2)) as f32, dot: (8 + layout::half()) as f32, tile: pane::TILE, title: 0.0 }
    }
    fn text_width(&self, text: &str, of: ListText) -> f32 {
        self.panes[0].text_width(text, of)
    }
    fn room(&self) -> (f32, f32) {
        let (w, h) = (self.win.width(), self.win.height());
        if w > 0 { (w as f32, h as f32) } else { (self.win.default_width() as f32, self.win.default_height() as f32) }
    }
    /// A sheet is inside the window.
    fn frame_room(&self) -> (f32, f32) {
        (self.room().0, f32::from(u16::MAX))
    }
    fn area(&self) -> (f32, f32, f32, f32) {
        place(&self.split, &self.win)
    }
    fn is_maximized(&self) -> bool {
        self.win.is_maximized()
    }
    fn is_mac(&self) -> bool {
        false
    }
    fn can_draw(&self, file: &Path) -> bool {
        gdk::Texture::from_filename(file).is_ok()
    }
}

/// Where it is in the window: x, y, width and height.
fn place(w: &impl IsA<gtk::Widget>, win: &adw::ApplicationWindow) -> (f32, f32, f32, f32) {
    w.compute_bounds(win).map_or((0.0, 0.0, 0.0, 0.0), |b| (b.x(), b.y(), b.width(), b.height()))
}
