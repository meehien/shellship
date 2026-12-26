//! What is below the panes: the panel with the transfers, and the line that is always there.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use shellship_ui::draw::{self, Btn, Job, Stage, Summary};
use shellship_ui::user;

use crate::{icons, layout};

/// A flat button with a picture, with words, or with both. It has less space at its sides than those of a window.
pub fn button(b: &Btn, press: impl Fn(&str, (f32, f32)) + 'static) -> gtk::Button {
    let Btn { id, label, icon, enabled, kind, tip, on, opens, usual, made: _ } = b;
    let w: gtk::Button = if *on { gtk::ToggleButton::builder().active(true).build().upcast() } else { gtk::Button::new() };
    w.set_valign(gtk::Align::Center);
    let picture = || icons::sign(icon).icon_name().unwrap_or_default();
    let mut classes = vec!["flat"];
    match (label.as_str(), icon.as_str()) {
        ("", _) => {
            w.set_icon_name(&picture());
            classes.push("circular");
        }
        (label, "") if *opens => {
            let words = layout::line(1);
            words.append(&gtk::Label::new(Some(label)));
            words.append(&gtk::Image::from_icon_name("pan-down-symbolic"));
            w.set_child(Some(&words));
        }
        (label, "") => w.set_label(label),
        (label, _) => w.set_child(Some(&adw::ButtonContent::builder().icon_name(picture()).label(label).build())),
    }
    classes.extend(layout::kind(*kind));
    // In place of those that GTK gives it.
    w.set_css_classes(&classes);
    w.set_tooltip_text(Some(tip.as_str()).filter(|t| !t.is_empty()));
    w.set_sensitive(*enabled);
    w.set_receives_default(*usual);
    let id = id.clone();
    w.connect_clicked(move |w| {
        // A press alone does not switch it: it shows what is so.
        if let Some(b) = w.downcast_ref::<gtk::ToggleButton>() {
            b.set_active(true);
        }
        press(&id, layout::below(w));
    });
    w
}

/// Put these in place of what is there.
pub fn fill<W: IsA<gtk::Widget>>(b: &gtk::Box, all: impl Iterator<Item = W>) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
    all.for_each(|w| b.append(&w));
}

/// A line of the transfers with the parts that change while it runs.
struct Row {
    widget: gtk::ListBoxRow,
    status: gtk::Label,
    bar: gtk::ProgressBar,
    job: Job,
}

pub struct Panel {
    pub widget: gtk::Revealer,
    all: gtk::Box,
    title: gtk::Label,
    then: (gtk::Label, gtk::DropDown),
    buttons: gtk::Box,
    pages: gtk::Stack,
    list: gtk::ListBox,
    rows: RefCell<Vec<Row>>,
    about: gtk::Label,
    foot: gtk::Label,
    empty: gtk::Label,
    shown: RefCell<Option<draw::Bottom>>,
}

impl Panel {
    pub fn new() -> Panel {
        let head = gtk::Box::builder().spacing(layout::units(1)).css_classes(["transfers-head"]).build();
        let (title, buttons) = (gtk::Label::builder().xalign(0.0).css_classes(["title"]).build(), layout::line(1));
        let about = gtk::Label::builder().xalign(0.0).css_classes(["meta"]).build();
        let left = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).build();
        left.append(&title);
        left.append(&about);
        head.append(&left);
        let then = (gtk::Label::builder().css_classes(["meta"]).valign(gtk::Align::Center).build(), gtk::DropDown::builder().valign(gtk::Align::Center).css_classes(["flat"]).build());
        then.1.connect_selected_notify(|d| user::then(d.selected() as usize));
        head.append(&then.0);
        head.append(&then.1);
        head.append(&buttons);
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["transfers"]).build();
        let jobs = gtk::ScrolledWindow::builder().child(&list).hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).build();
        let space = layout::units(3);
        let empty = gtk::Label::builder().wrap(true).css_classes(["meta"]).margin_top(space).margin_bottom(space).build();
        let pages = gtk::Stack::builder().vhomogeneous(false).build();
        pages.add_named(&jobs, Some("jobs"));
        pages.add_named(&empty, Some("empty"));
        let all = gtk::Box::builder().orientation(gtk::Orientation::Vertical).css_classes(["shellship-transfers"]).build();
        all.append(&edge());
        all.append(&head);
        all.append(&pages);
        let foot = gtk::Label::builder().xalign(0.0).css_classes(["meta", "transfers-foot"]).build();
        all.append(&foot);
        // Its list takes the room in the panel, and the panel takes none of the panes'.
        let widget = gtk::Revealer::builder().vexpand(false).transition_type(gtk::RevealerTransitionType::SlideUp).transition_duration(180).child(&all).build();
        Panel { widget, all, title, then, buttons, pages, list, rows: RefCell::default(), about, foot, empty, shown: RefCell::default() }
    }

    pub fn place(&self, open: bool, height: f32) {
        self.widget.set_reveal_child(open);
        self.all.set_height_request(height as i32);
    }

    pub fn show(&self, b: &draw::Bottom) {
        let was = self.shown.replace(Some(b.clone()));
        let was = was.as_ref();
        let draw::Bottom { panels, panel, panel_buttons, then, jobs, log: _, panel_empty, about, foot, log_tick: _, made: _ } = b;
        self.title.set_label(panels.get(*panel).map_or("", |p| {
            let draw::Panel { title, closes: _, kind: _, made: _ } = p;
            title
        }));
        if was.is_none_or(|w| w.then != *then) {
            self.then(then.as_ref(), was.and_then(|w| w.then.as_ref()));
        }
        if was.is_none_or(|w| w.panel_buttons != *panel_buttons) {
            fill(&self.buttons, panel_buttons.iter().map(|b| button(b, user::panel_button)));
        }
        self.jobs(jobs);
        for (w, text) in [(&self.about, about), (&self.foot, foot)] {
            w.set_label(text);
            w.set_visible(!text.is_empty());
        }
        self.empty.set_label(panel_empty);
        self.pages.set_visible_child_name(if panel_empty.is_empty() { "jobs" } else { "empty" });
    }

    fn then(&self, now: Option<&draw::Then>, was: Option<&draw::Then>) {
        let (label, choice) = &self.then;
        label.set_visible(now.is_some());
        choice.set_visible(now.is_some());
        let Some(now) = now else { return };
        let draw::Then { label: words, choices, chosen, tip, made: _ } = now;
        label.set_label(words);
        choice.set_tooltip_text(Some(tip));
        if was.is_none_or(|w| w.choices != *choices) {
            let all: Vec<&str> = choices.iter().map(String::as_str).collect();
            choice.set_model(Some(&gtk::StringList::new(&all)));
        }
        choice.set_selected(*chosen as u32);
    }

    fn jobs(&self, all: &[Job]) {
        let mut rows = self.rows.borrow_mut();
        for (n, j) in all.iter().enumerate() {
            match rows.get_mut(n) {
                Some(r) if form(&r.job) == form(j) => {
                    if r.job != *j {
                        progress(r, &j.status, j.fraction, j.busy);
                    }
                    r.job = j.clone();
                }
                was => {
                    let new = row(n, j);
                    if let Some(r) = was {
                        self.list.remove(&r.widget);
                        self.list.insert(&new.widget, n as i32);
                        *r = new;
                    } else {
                        self.list.append(&new.widget);
                        rows.push(new);
                    }
                }
            }
        }
        rows.drain(all.len()..).for_each(|r| self.list.remove(&r.widget));
    }
}

/// The edge above the panel, which makes it higher or lower. It moves with the pointer, so the way is measured in the window.
fn edge() -> gtk::Separator {
    let edge = gtk::Separator::builder().css_classes(["transfers-edge"]).build();
    edge.set_cursor_from_name(Some("row-resize"));
    let from = Rc::new(Cell::new(0.0));
    let y = |g: &gtk::GestureDrag, by: f64| g.start_point().zip(g.widget()).map_or(0.0, |((x, y), w)| layout::at(&w, x, y + by).1);
    let drag = gtk::GestureDrag::new();
    let start = from.clone();
    drag.connect_drag_begin(move |g, _, _| {
        g.set_state(gtk::EventSequenceState::Claimed);
        start.set(y(g, 0.0));
        user::panel_height(0.0, true);
    });
    drag.connect_drag_update(move |g, _, by| user::panel_height(y(g, by) - from.get(), false));
    edge.add_controller(drag);
    edge
}

/// The parts of a row that do not change while its transfer runs.
fn form(j: &Job) -> impl PartialEq + '_ {
    (&j.title, &j.route, &j.icon, j.stage, j.bar, j.bad, &j.buttons)
}

fn row(n: usize, j: &Job) -> Row {
    let Job { title, route, icon, status: said, stage, fraction, busy, bar: part, bad, buttons, made: _ } = j;
    let all = layout::line(2);
    let icon = icons::sign(icon);
    icon.set_valign(gtk::Align::Start);
    icon.set_margin_top(layout::half());
    icon.add_css_class("state-icon");
    all.append(&icon);
    let column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).spacing(layout::half()).build();
    column.append(&gtk::Label::builder().label(title).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::Middle).css_classes(["name"]).build());
    column.append(&gtk::Label::builder().label(route).visible(!route.is_empty()).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::Middle).css_classes(["meta"]).build());
    let bar = gtk::ProgressBar::builder().margin_top(layout::half()).visible(*part).build();
    column.append(&bar);
    let status = gtk::Label::builder().xalign(0.0).margin_top(layout::half()).wrap(true).selectable(*bad).css_classes(["meta", "status"]).build();
    column.append(&status);
    all.append(&column);
    for b in buttons {
        all.append(&button(b, move |id, at| user::job(n, id, at)));
    }
    let stage = match stage {
        Stage::Waiting => "waiting",
        Stage::Running => "running",
        Stage::Paused => "paused",
        Stage::Done => "done",
        Stage::Failed => "failed",
        Stage::Stopped => "stopped",
    };
    let widget = gtk::ListBoxRow::builder().child(&all).activatable(false).css_classes([stage]).build();
    let r = Row { widget, status, bar, job: j.clone() };
    progress(&r, said, *fraction, *busy);
    r
}

fn progress(r: &Row, status: &str, fraction: f32, busy: bool) {
    r.status.set_label(status);
    if busy { r.bar.pulse() } else { r.bar.set_fraction(f64::from(fraction)) }
}

/// The line under the panes: what runs, or that nothing does.
pub struct Summed {
    pub widget: gtk::Box,
    icon: gtk::Image,
    spinner: adw::Spinner,
    what: gtk::Label,
    bar: gtk::ProgressBar,
    status: gtk::Label,
    queue: gtk::Label,
    /// The buttons: what is kept in sync, and the one to pause.
    saved: gtk::Box,
    pause: gtk::Box,
    list: gtk::ToggleButton,
    shown: RefCell<Option<Summary>>,
}

impl Summed {
    pub fn new() -> Summed {
        let widget = gtk::Box::builder().spacing(layout::units(2)).css_classes(["activitybar"]).build();
        let icon = gtk::Image::builder().css_classes(["dim-label"]).build();
        let spinner = adw::Spinner::builder().width_request(layout::lines(1)).height_request(layout::lines(1)).visible(false).build();
        let what = gtk::Label::builder().ellipsize(gtk::pango::EllipsizeMode::Middle).css_classes(["meta"]).build();
        let bar = gtk::ProgressBar::builder().valign(gtk::Align::Center).width_request(layout::chars(26)).visible(false).build();
        let status = gtk::Label::builder().ellipsize(gtk::pango::EllipsizeMode::End).css_classes(["meta"]).build();
        let queue = gtk::Label::builder().css_classes(["meta"]).build();
        let (saved, pause) = (gtk::Box::default(), gtk::Box::default());
        let list = gtk::ToggleButton::builder().css_classes(["flat"]).build();
        list.connect_clicked(|b| {
            // A press alone does not switch it: it shows what is so.
            b.set_active(!b.is_active());
            user::run(&b.widget_name());
        });
        for w in [icon.upcast_ref::<gtk::Widget>(), spinner.upcast_ref(), what.upcast_ref(), bar.upcast_ref(), status.upcast_ref()] {
            widget.append(w);
        }
        widget.append(&gtk::Box::builder().hexpand(true).build());
        widget.append(&saved);
        widget.append(&queue);
        widget.append(&pause);
        widget.append(&list);
        let click = gtk::GestureClick::builder().button(gtk::gdk::BUTTON_SECONDARY).build();
        click.connect_pressed(|g, _, x, y| {
            g.set_state(gtk::EventSequenceState::Claimed);
            if let Some(w) = g.widget() {
                user::status_menu(layout::at(&w, x, y));
            }
        });
        widget.add_controller(click);
        Summed { widget, icon, spinner, what, bar, status, queue, saved, pause, list, shown: RefCell::default() }
    }

    /// The list of the transfers is open.
    pub fn list_open(&self, on: bool) {
        self.list.set_active(on);
    }

    pub fn show(&self, s: &Summary) {
        let Summary { summary, summary_part, jobs, saved, bad, icon, status, queue, busy, pause, shown, made: _ } = s;
        let was = self.shown.replace(Some(s.clone()));
        let was = was.as_ref();
        let active = *busy || pause.is_some();
        self.what.set_label(summary);
        layout::class(&self.what, "what", active);
        layout::class(&self.what, "meta", !active);
        self.icon.set_visible(!active);
        self.icon.set_icon_name(icons::sign(icon).icon_name().as_deref());
        self.spinner.set_visible(*busy);
        self.bar.set_visible(active);
        match summary_part {
            Some(part) => self.bar.set_fraction(f64::from(*part)),
            None => self.bar.pulse(),
        }
        self.status.set_label(status);
        self.queue.set_label(queue);
        if was.is_none_or(|w| w.pause != *pause) {
            fill(&self.pause, pause.iter().map(|b| button(b, user::panel_button)));
        }
        if was.is_none_or(|w| (&w.saved, w.bad) != (saved, *bad)) {
            fill(&self.saved, saved.iter().map(|b| {
                let w = button(b, |id, _| user::run(id));
                w.add_css_class("meta");
                layout::class(&w, "error", *bad);
                w
            }));
        }
        if was.is_none_or(|w| w.jobs != *jobs) {
            self.list.set_widget_name(&jobs.id);
            self.list.set_icon_name(&icons::sign(&jobs.icon).icon_name().unwrap_or_default());
            self.list.set_tooltip_text(Some(&jobs.tip));
            self.list.set_sensitive(jobs.enabled);
        }
        self.widget.set_visible(*shown);
    }
}
