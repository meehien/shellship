//! The bars of the window: the title bar with the menus, and the toolbar, which can be the title bar too.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use shellship_ui::draw::{self, Tool, ToolKind, ToolsAt};
use shellship_ui::user;

use crate::menu::{self, Menus};
use crate::{icons, layout, window};

/// A tool on the screen, with what is drawn of it.
struct Drawn {
    tool: Tool,
    widget: gtk::Widget,
}

pub struct Bars {
    /// All that is above the panes.
    pub top: gtk::Box,
    pub bottom: adw::Bin,
    pub left: adw::Bin,
    pub right: adw::Bin,
    menus: Rc<Menus>,
    shown: RefCell<Option<draw::Bars>>,
    drawn: RefCell<Vec<Drawn>>,
    menu_bar: RefCell<Option<gtk::PopoverMenuBar>>,
    /// The text of the search field is set, not typed.
    setting: Rc<Cell<bool>>,
    /// The words of the buttons, which go while the window is narrower than the bar with them.
    words: Rc<RefCell<Vec<gtk::Label>>>,
    pub narrow: adw::Breakpoint,
}

impl Bars {
    pub fn new(menus: &Rc<Menus>) -> Bars {
        let bin = adw::Bin::new;
        let words: Rc<RefCell<Vec<gtk::Label>>> = Rc::default();
        let narrow = adw::Breakpoint::new(narrower(1));
        let w = words.clone();
        narrow.connect_apply(move |_| w.borrow().iter().for_each(|l| l.set_visible(false)));
        let w = words.clone();
        narrow.connect_unapply(move |_| w.borrow().iter().for_each(|l| l.set_visible(true)));
        Bars {
            top: gtk::Box::new(gtk::Orientation::Vertical, 0),
            bottom: bin(),
            left: bin(),
            right: bin(),
            menus: menus.clone(),
            shown: RefCell::default(),
            drawn: RefCell::default(),
            menu_bar: RefCell::default(),
            setting: Rc::default(),
            words,
            narrow,
        }
    }

    pub fn show(&self, b: &draw::Bars) {
        let same = self.shown.borrow().as_ref().is_some_and(|was| form(was).0 == form(b).0);
        let narrowed = form(b).1;
        if !same {
            self.build(b);
        }
        let tools = b.tools_start.iter().chain(&b.tools_center).chain(&b.tools_end);
        for (d, t) in self.drawn.borrow_mut().iter_mut().zip(tools) {
            if !same || d.tool != *t {
                state(&d.widget, t.kind, &t.tip, t.on, t.enabled);
                d.tool = t.clone();
            }
            if t.kind == ToolKind::Search
                && let Some(e) = d.widget.downcast_ref::<gtk::SearchEntry>()
                && e.text() != narrowed
            {
                self.setting.set(true);
                e.set_text(narrowed);
                self.setting.set(false);
            }
        }
        self.shown.replace(Some(b.clone()));
    }

    /// Other pictures or shortcuts: everything anew the next time.
    pub fn forget(&self) {
        if let Some(b) = self.shown.take() {
            self.show(&b);
        }
    }

    /// The first menu of the menu bar, with the keyboard.
    pub fn open_menu(&self) {
        if let Some(m) = &*self.menu_bar.borrow() {
            menu::refresh(m);
            m.child_focus(gtk::DirectionType::TabForward);
            if let Some(first) = m.first_child() {
                first.activate();
            }
        }
    }

    fn build(&self, b: &draw::Bars) {
        self.drawn.borrow_mut().clear();
        self.words.borrow_mut().clear();
        while let Some(c) = self.top.first_child() {
            self.top.remove(&c);
        }
        for bin in [&self.bottom, &self.left, &self.right] {
            bin.set_child(gtk::Widget::NONE);
        }
        self.bottom.set_visible(b.tools && b.tools_at == ToolsAt::Bottom);
        let title = adw::HeaderBar::new();
        self.top.append(&title);
        with_menu(&title);
        self.menu_bar.replace(b.menu_bar.then(menu::bar));
        let on_top = b.tools && b.tools_at == ToolsAt::Top;
        let zone = |tools: &[Tool], way| self.zone(tools, way, b);
        if b.blend && on_top && !b.menu_bar {
            // One bar for all.
            title.pack_start(&program_icon(&title, 24));
            title.pack_start(&zone(&b.tools_start, gtk::Orientation::Horizontal));
            title.set_show_title(!b.tools_center.is_empty());
            if !b.tools_center.is_empty() {
                title.set_title_widget(Some(&zone(&b.tools_center, gtk::Orientation::Horizontal)));
            }
            if let Some(m) = &b.menu {
                title.pack_end(&self.main_menu(m, b));
            }
            title.pack_end(&zone(&b.tools_end, gtk::Orientation::Horizontal));
            self.fit(title.upcast_ref());
            return;
        }
        title.add_css_class("shellship-slim");
        if let Some(m) = &*self.menu_bar.borrow() {
            let icon = program_icon(&title, 16);
            if b.blend {
                title.pack_start(&icon);
                title.pack_start(m);
            } else {
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                line.append(&icon);
                line.append(m);
                self.top.append(&gtk::WindowHandle::builder().child(&line).css_classes(["shellship-tools"]).build());
            }
        } else if let Some(m) = b.menu.as_ref().filter(|_| !b.tools) {
            title.pack_end(&self.main_menu(m, b));
        }
        if !b.tools {
            return;
        }
        let side = matches!(b.tools_at, ToolsAt::Left | ToolsAt::Right);
        let way = if side { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal };
        let start = zone(&b.tools_start, way);
        let center = (!b.tools_center.is_empty()).then(|| zone(&b.tools_center, way));
        let last = zone(&b.tools_end, way);
        if let Some(m) = &b.menu {
            last.append(&self.main_menu(m, b));
        }
        let place = match b.tools_at {
            ToolsAt::Top => "top",
            ToolsAt::Bottom => "bottom",
            ToolsAt::Left => "left",
            ToolsAt::Right => "right",
        };
        let bar = gtk::CenterBox::builder().orientation(way).start_widget(&start).end_widget(&last).css_classes(["shellship-tools", place]).build();
        bar.set_center_widget(center.as_ref());
        with_menu(&bar);
        match b.tools_at {
            ToolsAt::Top => self.top.append(&gtk::WindowHandle::builder().child(&bar).build()),
            ToolsAt::Bottom => self.bottom.set_child(Some(&bar)),
            ToolsAt::Left => self.left.set_child(Some(&scrolled(&bar))),
            ToolsAt::Right => self.right.set_child(Some(&scrolled(&bar))),
        }
        if !side {
            self.fit(bar.upcast_ref());
        }
    }

    /// Its buttons, the first ones of `Back` and `Forward` and the like joined.
    fn zone(&self, tools: &[Tool], way: gtk::Orientation, bars: &draw::Bars) -> gtk::Box {
        let zone = gtk::Box::builder().orientation(way).spacing(layout::units(1)).css_classes(["shellship-zone"]).build();
        if way == gtk::Orientation::Horizontal {
            zone.set_valign(gtk::Align::Center);
        }
        for together in tools.chunk_by(|a, b| a.place == b.place) {
            let widgets = together.iter().map(|t| self.tool(t, way, bars));
            if let [_] = together {
                widgets.for_each(|w| zone.append(&w));
            } else {
                let linked = gtk::Box::builder().orientation(way).halign(gtk::Align::Center).css_classes(["linked"]).build();
                widgets.for_each(|w| {
                    w.remove_css_class("flat");
                    linked.append(&w);
                });
                zone.append(&linked);
            }
        }
        zone
    }

    fn tool(&self, t: &Tool, way: gtk::Orientation, bars: &draw::Bars) -> gtk::Widget {
        let w = self.made(t, way, bars);
        self.drawn.borrow_mut().push(Drawn { tool: t.clone(), widget: w.clone() });
        w
    }

    fn made(&self, t: &Tool, way: gtk::Orientation, bars: &draw::Bars) -> gtk::Widget {
        let Tool { id, label, icon, tip, shown, on, enabled, switches, opens, kind, place, made: _ } = t;
        let side = way == gtk::Orientation::Vertical;
        let w: gtk::Widget = match kind {
            ToolKind::Button => {
                let content = if *shown { self.words(label, icon, bars) } else { icons::icon(icon) };
                let b = self.button(id, &content, *switches, *opens);
                b.add_css_class("flat");
                if *shown {
                    b.add_css_class("shellship-action");
                } else if !opens {
                    b.add_css_class("image-button");
                }
                b
            }
            ToolKind::Search => self.search(label),
            ToolKind::Space => gtk::Box::builder().css_classes(["shellship-space"]).build().upcast(),
            ToolKind::Flexible => gtk::Box::builder().css_classes(["shellship-space"]).hexpand(!side).vexpand(side).build().upcast(),
            ToolKind::Separator => {
                let across = if side { gtk::Orientation::Horizontal } else { gtk::Orientation::Vertical };
                gtk::Separator::builder().orientation(across).css_classes(["shellship-separator"]).build().upcast()
            }
        };
        // For the menu of the bar.
        w.set_widget_name(&format!("tb-{place}"));
        state(&w, *kind, tip, *on, *enabled);
        w
    }

    /// The words of a button, with its picture where the bar has pictures.
    fn words(&self, label: &str, icon: &str, bars: &draw::Bars) -> gtk::Widget {
        let under = bars.tools_under;
        let way = if under { gtk::Orientation::Vertical } else { gtk::Orientation::Horizontal };
        let b = gtk::Box::builder().orientation(way).spacing(if under { layout::half() / 2 } else { layout::units(1) }).halign(gtk::Align::Center).build();
        if bars.tools_pictures {
            b.append(&icons::icon(icon));
        }
        let word = gtk::Label::new(Some(label));
        b.append(&word);
        if bars.tools_pictures {
            self.words.borrow_mut().push(word);
        }
        b.upcast()
    }

    fn button(&self, id: &str, content: &gtk::Widget, switches: bool, opens: bool) -> gtk::Widget {
        let id = id.to_string();
        if opens {
            let b = gtk::MenuButton::builder().child(content).build();
            self.menus.button(&b, move |at| user::tool(&id, at));
            return b.upcast();
        }
        let b: gtk::Button = if switches { gtk::ToggleButton::new().upcast() } else { gtk::Button::new() };
        b.set_child(Some(content));
        b.connect_clicked(move |b| {
            user::tool(&id, layout::below(b));
            // A press alone does not switch it: it shows what is so.
            if let Some(b) = b.downcast_ref::<gtk::ToggleButton>() {
                b.set_active(!b.is_active());
            }
        });
        b.upcast()
    }

    fn search(&self, label: &str) -> gtk::Widget {
        let e = gtk::SearchEntry::builder().placeholder_text(label).max_width_chars(28).css_classes(["shellship-search"]).build();
        // It is about the active tab, whose text it shows.
        e.set_search_delay(0);
        let setting = self.setting.clone();
        e.connect_changed(move |e| {
            if !setting.get() {
                user::narrow(&e.text());
            }
        });
        let keys = gtk::EventControllerKey::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
        let weak = e.downgrade();
        keys.connect_key_pressed(move |_, key, _, held| {
            let text = weak.upgrade().map(|e| e.text()).unwrap_or_default();
            glib::Propagation::from(user::search_key(window::name(key).as_deref(), window::held_in(held), &text))
        });
        e.add_controller(keys);
        // It has a width of its own, and does not push the others aside.
        e.set_hexpand(false);
        e.upcast()
    }

    /// The words go below the least width of the bar with them, which is known once it has its style.
    fn fit(&self, bar: &gtk::Widget) {
        let (bar, narrow) = (bar.clone(), self.narrow.clone());
        let any = !self.words.borrow().is_empty();
        glib::idle_add_local_once(move || narrow.set_condition(Some(&narrower(if any { (bar.measure(gtk::Orientation::Horizontal, -1).0 - 1).max(1) } else { 1 }))));
    }

    fn main_menu(&self, m: &Tool, bars: &draw::Bars) -> gtk::Widget {
        let w = self.made(m, gtk::Orientation::Horizontal, bars);
        w.set_widget_name("menu-button");
        if let Some(b) = w.downcast_ref::<gtk::MenuButton>() {
            b.set_primary(true);
        }
        w
    }
}

/// What the widgets are made for, and the text of the search; the rest is their state.
fn form(b: &draw::Bars) -> (impl PartialEq + use<>, &str) {
    let draw::Bars { blend, menu_bar, menu_titles: _, tools, tools_at, tools_start, tools_center, tools_end, tools_under, tools_pictures, menu, narrowed, made: _ } = b;
    let of = |all: &[Tool]| all.iter().cloned().map(|t| Tool { tip: String::new(), on: false, enabled: true, ..t }).collect::<Vec<_>>();
    (((*blend, *menu_bar, *tools, *tools_at, *tools_under, *tools_pictures, menu.clone()), of(tools_start), of(tools_center), of(tools_end)), narrowed)
}

fn state(w: &gtk::Widget, kind: ToolKind, tip: &str, on: bool, enabled: bool) {
    w.set_sensitive(enabled || !matches!(kind, ToolKind::Button));
    w.set_tooltip_text(Some(tip).filter(|t| !t.is_empty()));
    if let Some(b) = w.downcast_ref::<gtk::ToggleButton>() {
        b.set_active(on);
    }
}

/// The program's picture at the start of the title bar, in place of the one that GTK puts among the buttons of the window.
fn program_icon(title: &adw::HeaderBar, size: i32) -> gtk::Image {
    let all = gtk::Settings::default().and_then(|s| s.gtk_decoration_layout()).unwrap_or_default();
    let without = |side: &str| side.split(',').filter(|b| *b != "icon").collect::<Vec<_>>().join(",");
    title.set_decoration_layout(Some(&all.split(':').map(without).collect::<Vec<_>>().join(":")));
    let space = layout::units(1);
    gtk::Image::builder().icon_name(gtk::Window::default_icon_name().unwrap_or_default()).pixel_size(size).name("program-icon").margin_start(space).margin_end(space).build()
}

/// Its buttons never make the window higher.
fn scrolled(bar: &gtk::CenterBox) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vscrollbar_policy(gtk::PolicyType::External).child(bar).build()
}

fn narrower(width: i32) -> adw::BreakpointCondition {
    adw::BreakpointCondition::new_length(adw::BreakpointConditionLengthType::MaxWidth, f64::from(width), adw::LengthUnit::Px)
}

/// The menu to change the bar. Before the title bar's own, which would open instead.
fn with_menu(bar: &impl IsA<gtk::Widget>) {
    let click = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).propagation_phase(gtk::PropagationPhase::Capture).build();
    click.connect_pressed(|g, _, x, y| {
        g.set_state(gtk::EventSequenceState::Claimed);
        let Some(bar) = g.widget() else { return };
        let mut under = std::iter::successors(bar.pick(x, y, gtk::PickFlags::DEFAULT), gtk::Widget::parent);
        let place = under.find_map(|w| w.widget_name().strip_prefix("tb-").map(String::from)).unwrap_or_default();
        user::bar_menu(&place, layout::at(&bar, x, y));
    });
    bar.add_controller(click);
}
