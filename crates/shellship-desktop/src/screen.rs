//! The window: what shellship-ui says is drawn by the interface in `ui/`. Each value becomes a struct of
//! `ui/types.slint` in one place here, and the models of the one before are used again (`models.rs`), so that only what
//! has changed is drawn.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use shellship_ui::draw::{self, BtnKind, Fold, FrameKind, Link, Mark, PaneState, PanelKind, Panes, RowKind, Sort, Tone, ToolKind, ToolsAt, ViewMode};
use shellship_ui::menu::MenuRequest;
use shellship_ui::screen::ListText;
use shellship_ui::{Metrics, Screen};
use slint::winit_030::{WinitWindowAccessor, winit, winit::window::UserAttentionType};
use slint::{Color, ComponentHandle, Global, Image, Model, ModelRc, SharedString};

use crate::menus::Menus;
use crate::models::{List, keep, reuse};
use crate::ui;

pub struct Window {
    pub ui: ui::AppWindow,
    pub menus: Menus,
    /// The file that is shown as a picture, already read.
    picture: RefCell<Option<(PathBuf, Image)>>,
    /// Something is drawn when this event is over.
    due: Cell<bool>,
    /// The windows beside this one. A test has a single window, and draws them in it.
    beside: RefCell<Vec<Rc<Beside>>>,
    pub many: Cell<bool>,
    /// The one of them that has the keyboard.
    front: RefCell<String>,
    colours: RefCell<Option<draw::Theme>>,
    /// Where the tabs of each pane are, since one of them is dragged.
    tabs: RefCell<[Vec<(f32, f32, f32, f32)>; 2]>,
}

struct Beside {
    id: String,
    ui: ui::FrameWindow,
    focus: Cell<i32>,
}

impl Beside {
    fn dye(&self, t: &draw::Theme) {
        dye(&self.ui, t);
        if let (Some(bar), Some(text)) = (t.toolbar, t.text) {
            self.ui.window().with_winit_window(|w| crate::system::dress_beside(w, t.dark, bar, text));
        }
    }
}

thread_local! {
    static WINDOW: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
}

/// It exists from the start of the program to its end.
pub fn window() -> Rc<Window> {
    WINDOW.with_borrow(Clone::clone).expect("the window")
}

impl Window {
    pub fn start(ui: ui::AppWindow) -> Rc<Window> {
        let w = Rc::new(Window { ui, menus: Menus::default(), picture: RefCell::default(), due: Cell::new(false), beside: RefCell::default(), many: Cell::new(false), front: RefCell::default(), colours: RefCell::default(), tabs: RefCell::default() });
        w.set_mac(cfg!(target_os = "macos"));
        w.ui.set_menus(w.menus.model());
        WINDOW.set(Some(w.clone()));
        w
    }

    /// Bars and buttons as macOS has them.
    pub fn set_mac(&self, on: bool) {
        self.ui.set_mac(on);
        self.ui.global::<ui::M>().set_mac(on);
    }

    /// Before a picture is drawn: what has changed belongs in it, because the next one comes a refresh of the screen
    /// later. No timers run here, as they do things that can wait until it is drawn.
    pub fn ready(&self) {
        if self.due.get() {
            shellship_ui::ready();
            self.show_menus();
        }
    }

    /// In the window that has the keyboard.
    fn show_menus(&self) {
        if self.menus.show(&self.ui) {
            let front = self.front.borrow();
            let model = |here: bool| if here { self.menus.model() } else { ModelRc::default() };
            let beside = self.beside.borrow();
            self.ui.set_menus(model(!beside.iter().any(|b| b.id == *front)));
            beside.iter().for_each(|b| b.ui.set_menus(model(b.id == *front)));
        }
    }

    /// The window with the keyboard is this one of those beside the main one, or the main one ("").
    pub fn fronted(&self, id: &str) {
        if *self.front.borrow() != id {
            self.menus.close();
            self.front.replace(id.into());
        }
        shellship_ui::user::front(id);
    }

    /// The windows beside the main one are there as `all` says, each with those that are over it.
    fn show_beside(&self, all: &[Rc<draw::Frame>]) {
        let gone: Vec<_> = self.beside.borrow_mut().extract_if(.., |b| all.iter().all(|s| s.id != b.id)).collect();
        for b in gone {
            if *self.front.borrow() == b.id {
                self.front.take();
            }
            // It fails only when the loop has ended.
            let _ = b.ui.hide();
        }
        for s in all.iter().filter(|s| s.kind == FrameKind::Window) {
            let there = self.beside.borrow().iter().find(|b| b.id == s.id).cloned();
            let b = match there {
                Some(b) => b,
                None => match self.open_beside(s) {
                    Ok(b) => b,
                    Err(e) => {
                        eprintln!("shellship: no window for {}: {e}", s.title);
                        continue;
                    }
                },
            };
            let old = b.ui.get_frames();
            let mine = all.iter().filter(|x| x.id == s.id || x.over == s.id);
            b.ui.set_frames(reuse(Some(&old), mine.map(|s| self.frame(&old, s)).collect()));
            // Asked for again, or on a field of it.
            if b.focus.replace(s.focus_tick) != s.focus_tick && s.focus.is_empty() {
                b.ui.window().with_winit_window(winit::window::Window::focus_window);
            }
        }
    }

    fn open_beside(&self, s: &draw::Frame) -> Result<Rc<Beside>, slint::PlatformError> {
        let b = Rc::new(Beside { id: s.id.clone(), ui: ui::FrameWindow::new()?, focus: Cell::new(s.focus_tick) });
        crate::wire::connect(&b.ui);
        b.ui.global::<ui::M>().set_mac(self.ui.get_mac());
        let (w, main) = (b.ui.window(), self.ui.window());
        // One that has the height of its content says so in a moment.
        let height = if s.height > 0.0 { s.height } else { 240.0 };
        b.ui.set_least_width((s.width * 0.6).max(320.0));
        b.ui.set_least_height(if s.height > 0.0 { (s.height * 0.5).max(240.0) } else { 120.0 });
        w.set_size(slint::LogicalSize::new(s.width, height));
        let (weak, asked) = (b.ui.as_weak(), Cell::new(0.0_f32));
        b.ui.on_needs(move |height| {
            let Some(ui) = weak.upgrade().filter(|_| (asked.replace(height) - height).abs() > 0.5) else { return };
            let (w, most) = (ui.window(), window().screen_height() * 0.9);
            let width = w.size().to_logical(w.scale_factor()).width;
            w.set_size(slint::LogicalSize::new(width, height.min(most)));
        });
        // In the middle of the main one, and in front of it.
        let (at, room, scale) = (main.position(), main.size(), main.scale_factor());
        let middle = |at: i32, room: u32, size: f32| at + (room as i32 - (size * scale) as i32) / 2;
        w.set_position(slint::PhysicalPosition::new(middle(at.x, room.width, s.width), middle(at.y, room.height, height)));
        crate::start::beside(&b.ui, &b.id);
        b.ui.show()?;
        if let Some(t) = &*self.colours.borrow() {
            b.dye(t);
        }
        // The system makes the window, and with it the title bar, a little later.
        let weak = Rc::downgrade(&b);
        let _ = slint::spawn_local(async move {
            let Some(b) = weak.upgrade() else { return };
            if b.ui.window().winit_window().await.is_ok()
                && let Some(t) = &*window().colours.borrow()
            {
                b.dye(t);
            }
        });
        self.front.replace(b.id.clone());
        self.beside.borrow_mut().push(b.clone());
        Ok(b)
    }

    /// Of the screen that this window is on.
    fn screen_height(&self) -> f32 {
        let of = |w: &winit::window::Window| w.current_monitor().map(|m| m.size().height as f32 / w.scale_factor() as f32);
        self.ui.window().with_winit_window(of).flatten().unwrap_or(800.0)
    }

    fn frame(&self, old: &ModelRc<ui::Frame>, s: &draw::Frame) -> ui::Frame {
        frame(old.iter().find(|o| o.id == s.id.as_str()).unwrap_or_default(), s, |p| self.image(p))
    }

    fn draw(&self) {
        self.due.set(false);
        shellship_ui::render();
        self.show_menus();
        // Slint waits with a picture until a refresh of the screen after the last one. This one is asked for
        // directly, because the window draws only what has changed and is done long before.
        if cfg!(windows) {
            self.ui.window().with_winit_window(winit::window::Window::request_redraw);
        }
    }

    /// A file as a picture. It is read once.
    fn image(&self, file: &Path) -> Option<Image> {
        let mut last = self.picture.borrow_mut();
        if last.as_ref().is_none_or(|(f, _)| f != file) {
            *last = Image::load_from_path(file).ok().map(|i| (file.to_path_buf(), i));
        }
        last.as_ref().map(|(_, i)| i.clone())
    }
}

impl Window {
    /// In an answer to `Act.tabs-asked`: all tabs of a pane say it, in any order.
    pub fn tab_is_at(&self, p: usize, tab: usize, place: (f32, f32, f32, f32)) {
        let mut all = self.tabs.borrow_mut();
        let of = &mut all[p];
        of.resize(of.len().max(tab + 1), place);
        of[tab] = place;
    }
}

impl Screen for Window {
    fn layout(&self, l: &draw::Layout) {
        let ui = &self.ui;
        let draw::Layout { sidebar, sidebar_width, panes, active, share, bottom, bottom_height, made: _ } = l;
        ui.set_sidebar(*sidebar);
        ui.set_sidebar_width(*sidebar_width);
        ui.set_share(*share);
        ui.set_bottom(*bottom);
        ui.set_bottom_height(*bottom_height);
        ui.set_panes(match panes { Panes::Side => "side", Panes::Stacked => "stacked", Panes::One => "one" }.into());
        ui.set_active(*active as i32);
    }

    fn pane(&self, n: usize, p: &draw::Pane, s: &draw::Spot) {
        let ui = &self.ui;
        let draw::Spot { status, scroll_tick, scroll_row, top_tick, made: _ } = s;
        let s = ui::Spot { status: status.into(), scroll_tick: *scroll_tick, scroll_row: *scroll_row, top_tick: *top_tick };
        let tabs = self.tabs.borrow();
        if n == 0 {
            ui.set_pane0(pane(&ui.get_pane0(), p, &tabs[0]));
            ui.set_spot0(s);
        } else {
            ui.set_pane1(pane(&ui.get_pane1(), p, &tabs[1]));
            ui.set_spot1(s);
        }
    }

    fn tools(&self, b: &draw::Bars) {
        let ui = &self.ui;
        let draw::Bars { blend, menu_bar, menu_titles, tools, tools_at, tools_start, tools_center, tools_end, tools_under, tools_pictures, menu, narrowed, made: _ } = b;
        ui.global::<ui::Act>().set_narrowed(narrowed.into());
        ui.set_blend(*blend);
        ui.set_tools_at(match tools_at { ToolsAt::Top => "top", ToolsAt::Bottom => "bottom", ToolsAt::Left => "left", ToolsAt::Right => "right" }.into());
        ui.set_menu_bar(*menu_bar);
        ui.set_menu_titles(keep(Some(&ui.get_menu_titles()), menu_titles.iter().map(Into::into).collect()));
        ui.set_tools(*tools);
        ui.set_tools_under(*tools_under);
        ui.set_tools_pictures(*tools_pictures);
        ui.set_tools_more(menu.is_some());
        ui.set_tools_menu(menu.as_ref().map(tool).unwrap_or_default());
        let zone = |old: ModelRc<ui::Tool>, all: &[draw::Tool]| reuse(Some(&old), all.iter().map(tool).collect());
        ui.set_tools_start(zone(ui.get_tools_start(), tools_start));
        ui.set_tools_center(zone(ui.get_tools_center(), tools_center));
        ui.set_tools_end(zone(ui.get_tools_end(), tools_end));
    }

    fn places(&self, all: &[draw::Place]) {
        self.ui.set_places(reuse(Some(&self.ui.get_places()), all.iter().map(place).collect()));
    }

    fn bottom(&self, b: &draw::Bottom) {
        let ui = &self.ui;
        let draw::Bottom { panels, panel, panel_buttons, then: _, jobs, log, panel_empty, about, foot, log_tick, made: _ } = b;
        let one = |p: &draw::Panel| {
            let draw::Panel { title, closes, kind, made: _ } = p;
            ui::Panel { title: title.into(), closes: *closes, log: match kind { PanelKind::Jobs => false, PanelKind::Log => true } }
        };
        ui.set_panels(reuse(Some(&ui.get_panels()), panels.iter().map(one).collect()));
        ui.set_panel(*panel as i32);
        ui.set_panel_buttons(buttons(Some(&ui.get_panel_buttons()), panel_buttons));
        let old = ui.get_jobs();
        ui.set_jobs(reuse(Some(&old), jobs.iter().enumerate().map(|(n, j)| job(old.row_data(n).as_ref(), j)).collect()));
        ui.set_panel_empty(panel_empty.into());
        ui.set_panel_about(about.into());
        ui.set_panel_foot(foot.into());
        ui.set_log(List::of(&ui.get_log(), log, line));
        ui.set_log_tick(*log_tick);
    }

    fn summary(&self, s: &draw::Summary) {
        let ui = &self.ui;
        let draw::Summary { at, summary, part, busy, jobs, saved, bad, made: _ } = s;
        ui.set_summary(summary.into());
        ui.set_summary_part(part.unwrap_or(-1.0));
        ui.set_summary_busy(*busy);
        ui.set_summary_at(*at as i32);
        ui.set_summary_jobs(button(jobs));
        ui.set_has_saved(saved.is_some());
        ui.set_summary_saved(saved.as_ref().map(button).unwrap_or_default());
        ui.set_saved_bad(*bad);
    }

    fn frames(&self, all: &[Rc<draw::Frame>]) {
        let old = self.ui.get_frames();
        self.show_beside(all);
        let here = all.iter().filter(|s| s.kind == FrameKind::Sheet && s.over.is_empty());
        self.ui.set_frames(reuse(Some(&old), here.map(|s| self.frame(&old, s)).collect()));
        if all.iter().all(|s| s.picture.is_none()) {
            self.picture.take();
        }
    }

    fn theme(&self, t: &draw::Theme) {
        dye(&self.ui, t);
        self.beside.borrow().iter().for_each(|b| b.dye(t));
        self.colours.replace(Some(t.clone()));
    }
    fn caption(&self, text: &str) {
        self.ui.set_caption(text.into());
    }
    fn toast(&self, text: &str) {
        let front = self.front.borrow();
        self.ui.set_toast(if front.is_empty() { text } else { "" }.into());
        self.beside.borrow().iter().for_each(|b| b.ui.set_toast(if b.id == *front { text } else { "" }.into()));
    }
    fn focus(&self) {
        self.ui.set_focus_tick(self.ui.get_focus_tick().wrapping_add(1));
    }

    fn drag(&self, d: Option<&draw::Drag>) {
        let ui = &self.ui;
        if let Some(d) = d {
            let draw::Drag { drag_text, drag_x, drag_y, made: _ } = d;
            ui.set_drag_text(drag_text.into());
            ui.set_drag_x(*drag_x);
            ui.set_drag_y(*drag_y);
        }
        ui.set_dragging(d.is_some());
    }
    fn row_at(&self, p: usize, (x, y): (f32, f32)) -> Option<usize> {
        usize::try_from(self.ui.invoke_row_at(p as i32, x, y)).ok()
    }
    fn tab_place(&self, p: usize, tab: usize) -> Option<(f32, f32, f32, f32)> {
        self.tabs.borrow()[p].get(tab).copied()
    }

    fn menu(&self, m: MenuRequest) {
        self.menus.open(m);
    }
    fn close_menus(&self) {
        self.menus.close();
    }
    fn open_menu_bar(&self) {
        self.menus.enter_bar();
    }

    fn redraw(&self) {
        if !self.due.replace(true) {
            slint::Timer::single_shot(Duration::ZERO, || window().draw());
        }
    }

    fn attention(&self, _: &str) {
        self.ui.window().with_winit_window(|w| {
            if !w.has_focus() {
                w.request_user_attention(Some(UserAttentionType::Informational));
            }
        });
    }

    fn quit(&self) {
        // It fails only when the loop has ended.
        let _ = slint::quit_event_loop();
    }

    fn metrics(&self) -> Metrics {
        // The bar of a list lies over its right side.
        Metrics { character: 7.0, line: 18.0, letter: 7.0, unit: 6.0, bar: 14.0, head: 24.0, cell: 19.0, name: 50.0, dot: 12.0, tile: 116.0, title: self.ui.get_title_height() }
    }
    fn text_width(&self, text: &str, of: ListText) -> f32 {
        let ui = &self.ui;
        ui.set_ruler_text(text.into());
        ui.set_ruler_mono(of == ListText::Mono);
        ui.set_ruler_title(of == ListText::Title);
        // The arrow with its space.
        ui.get_ruler_width() + if of == ListText::Title { 14.0 } else { 0.0 }
    }
    fn room(&self) -> (f32, f32) {
        let w = self.ui.window();
        let s = w.size().to_logical(w.scale_factor());
        (s.width, s.height)
    }
    fn area(&self) -> (f32, f32, f32, f32) {
        let ui = &self.ui;
        (ui.get_area_x(), ui.get_area_y(), ui.get_area_width(), ui.get_area_height())
    }
    fn is_maximized(&self) -> bool {
        self.ui.window().is_maximized()
    }
    fn has_windows(&self) -> bool {
        self.many.get()
    }
    fn is_mac(&self) -> bool {
        self.ui.get_mac()
    }
    fn can_draw(&self, file: &Path) -> bool {
        // It may be another one than the last time.
        self.picture.take();
        self.image(file).is_some()
    }
}

// ---- each value as the interface has it ----------------------------------------------------------------

/// The colours and measures of a window: each has its own.
fn dye<'a, U: ComponentHandle>(ui: &'a U, t: &draw::Theme)
where
    ui::C<'a>: Global<'a, U>,
    ui::M<'a>: Global<'a, U>,
{
    let draw::Theme {
        dark, window, text, list, toolbar, sidebar, popover, card, accent, accent_text, on_accent, border, zebra, secondary, faint, bar, line,
        other_selection, icon, hover, tint, tint_strong, tab, panel, trough, folder, font, small, list_text, mono, wide_tabs, tab_bar, tab_tint,
        desktop_icons: _, made: _
    } = t;
    let c = ui.global::<ui::C>();
    c.set_window(colour(*window));
    c.set_text(colour(*text));
    c.set_list(colour(*list));
    c.set_toolbar(colour(*toolbar));
    c.set_sidebar(colour(*sidebar));
    c.set_popover(colour(*popover));
    c.set_card(colour(*card));
    c.set_accent(colour(*accent));
    c.set_accent_text(colour(*accent_text));
    c.set_on_accent(colour(*on_accent));
    c.set_border(colour(*border));
    c.set_zebra(colour(*zebra));
    c.set_secondary(colour(*secondary));
    c.set_faint(colour(*faint));
    c.set_bar(colour(*bar));
    c.set_line(colour(*line));
    c.set_other_selection(colour(*other_selection));
    c.set_icon(colour(*icon));
    c.set_hover(colour(*hover));
    c.set_tint(colour(*tint));
    c.set_tint_strong(colour(*tint_strong));
    c.set_tab(colour(*tab));
    c.set_panel(colour(*panel));
    c.set_trough(colour(*trough));
    c.set_folder(colour(*folder));
    c.set_dark(*dark);
    let m = ui.global::<ui::M>();
    m.set_font(*font);
    m.set_small(*small);
    m.set_list(*list_text);
    m.set_mono(mono.into());
    m.set_wide_tabs(*wide_tabs);
    m.set_tab_bar(*tab_bar);
    m.set_tab_tint(*tab_tint);
}

/// None is transparent.
pub fn colour(c: Option<draw::Colour>) -> Color {
    c.map(|c| Color::from_argb_u8(c.a, c.r, c.g, c.b)).unwrap_or_default()
}

/// Of a server: see `Side` in types.slint.
fn link(l: Link) -> i32 {
    match l { Link::None => 0, Link::Off => 1, Link::Connecting => 2, Link::On => 3 }
}

fn button(b: &draw::Btn) -> ui::Btn {
    let draw::Btn { id, label, icon, enabled, kind, tip, on, opens, usual, made: _ } = b;
    ui::Btn {
        id: id.into(),
        label: label.into(),
        icon: icon.into(),
        enabled: *enabled,
        kind: match kind { BtnKind::Plain => "", BtnKind::Primary => "primary", BtnKind::Danger => "danger" }.into(),
        tip: tip.into(),
        on: *on,
        opens: *opens,
        usual: *usual,
    }
}

fn buttons(old: Option<&ModelRc<ui::Btn>>, all: &[draw::Btn]) -> ModelRc<ui::Btn> {
    reuse(old, all.iter().map(button).collect())
}

fn columns(old: &ModelRc<ui::Column>, all: &[draw::Column]) -> ModelRc<ui::Column> {
    let one = |c: &draw::Column| {
        let draw::Column { id, title, width, right, mono, tags, sort, icon, cut: _, made: _ } = c;
        ui::Column {
            id: id.into(),
            title: title.into(),
            width: *width,
            right: *right,
            mono: *mono,
            tags: *tags,
            sort: match sort { Sort::None => 0, Sort::Up => 1, Sort::Down => 2 },
            icon: *icon,
        }
    };
    reuse(Some(old), all.iter().map(one).collect())
}

fn entry(e: &draw::Entry, old: Option<&ui::Entry>) -> ui::Entry {
    let draw::Entry { name, icon, cells, tags, sign, sign_colour, tip, header, open, selected, current, dim, made: _ } = e;
    ui::Entry {
        name: name.into(),
        icon: icon.into(),
        cells: keep(old.map(|o| &o.cells), cells.iter().map(Into::into).collect()),
        tags: keep(old.map(|o| &o.tags), tags.iter().map(|c| colour(Some(*c))).collect()),
        sign: sign.into(),
        sign_colour: colour(*sign_colour),
        tip: tip.into(),
        header: *header,
        open: *open,
        selected: *selected,
        current: *current,
        dim: *dim,
    }
}

/// `places`: where the tabs are, if one of them is dragged.
fn pane(old: &ui::Pane, p: &draw::Pane, places: &[(f32, f32, f32, f32)]) -> ui::Pane {
    let draw::Pane {
        tabs, crumbs, columns: cols, rows, active, mode, row_height, icon_size, zebra, status_bar, name_width, state, message, message_icon, ways, empty,
        editing, path, filtering, filter, before, after, drop, into, landing, made: _
    } = p;
    let tab = |t: &draw::Tab| {
        let draw::Tab { title, icon, tip, pinned, colour: c, on, off, closes, made: _ } = t;
        ui::Tab { title: title.into(), icon: icon.into(), tip: tip.into(), pinned: *pinned, coloured: c.is_some(), colour: colour(*c), on: *on, off: *off, closes: *closes }
    };
    let crumb = |c: &draw::Crumb| {
        let draw::Crumb { text, tip, last, sign, made: _ } = c;
        ui::Crumb { text: text.into(), tip: tip.into(), last: *last, sign: *sign }
    };
    let beside = |old: Option<&ModelRc<ui::Entry>>, all: &[draw::Entry]| {
        reuse(old, all.iter().enumerate().map(|(n, e)| entry(e, old.and_then(|o| o.row_data(n)).as_ref())).collect())
    };
    ui::Pane {
        tabs: reuse(Some(&old.tabs), tabs.iter().map(tab).collect()),
        crumbs: reuse(Some(&old.crumbs), crumbs.iter().map(crumb).collect()),
        columns: columns(&old.columns, cols),
        rows: List::of(&old.rows, rows, entry),
        active: *active,
        mode: match mode { ViewMode::List => "list", ViewMode::Icons => "icons", ViewMode::Columns => "columns" }.into(),
        row_height: *row_height,
        icon_size: *icon_size,
        zebra: *zebra,
        status_bar: *status_bar,
        name_width: *name_width,
        state: match state { PaneState::List => "", PaneState::Loading => "loading", PaneState::Message => "message" }.into(),
        message: message.into(),
        message_icon: message_icon.into(),
        ways: buttons(Some(&old.ways), ways),
        empty: empty.into(),
        editing: *editing,
        path: path.into(),
        filtering: *filtering,
        filter: filter.into(),
        before: reuse(Some(&old.before), before.iter().enumerate().map(|(n, all)| beside(old.before.row_data(n).as_ref(), all)).collect()),
        after: beside(Some(&old.after), after),
        drop: *drop,
        into: into.map_or(-1, |r| r as i32),
        // In the middle between two.
        landing: landing.and_then(|l| {
            let left = places.get(l).map(|t| t.0);
            let right = l.checked_sub(1).and_then(|b| places.get(b)).map(|t| t.0 + t.2);
            left.zip(right).map(|(l, r)| (l + r) / 2.0).or(left).or(right)
        }).unwrap_or(-1.0),
    }
}

fn line(l: &draw::Line, old: Option<&ui::Line>) -> ui::Line {
    let draw::Line { cells, detail, icon, colour: c, mark, check, tip, selected, current, header, made: _ } = l;
    ui::Line {
        cells: keep(old.map(|o| &o.cells), cells.iter().map(Into::into).collect()),
        detail: detail.into(),
        icon: icon.into(),
        colour: colour(*c),
        coloured: c.is_some(),
        mark: match mark { Mark::Usual => 0, Mark::Dim => 1, Mark::Problem => 2 },
        check: match check { None => 0, Some(false) => 1, Some(true) => 2 },
        tip: tip.into(),
        selected: *selected,
        current: *current,
        header: *header,
    }
}

/// The colours of a small picture of the window.
fn small(l: &draw::Look) -> ui::Look {
    let draw::Look { accent, window, toolbar, text, secondary, list, alternate, inactive_selection, bars, lines, folder, made: _ } = l;
    let c = |c: &draw::Colour| colour(Some(*c));
    ui::Look {
        accent: c(accent),
        window: c(window),
        toolbar: c(toolbar),
        text: c(text),
        secondary: c(secondary),
        list: c(list),
        alternate: c(alternate),
        inactive_selection: c(inactive_selection),
        bars: c(bars),
        lines: c(lines),
        folder: c(folder),
    }
}

fn row(old: Option<&ui::Row>, r: &draw::Row) -> ui::Row {
    let draw::Row {
        id, kind, title, help, value, hint, detail, icon, choices, choice, on, enabled, changed, bad, warns, unit, range, colour: c, cells, buttons: own,
        badges, looks, tools: _, part, among, mono, colours: _, wide, lines: _, tip, at: _, head, fixed, opens: _, made: _
    } = r;
    let kind = match kind {
        RowKind::Heading => "heading",
        RowKind::Line => "line",
        RowKind::Switch => "switch",
        RowKind::Choice => "choice",
        RowKind::Combo => "combo",
        RowKind::Number => "number",
        RowKind::Text => "text",
        RowKind::Password => "password",
        RowKind::File => "file",
        RowKind::Colour => "colour",
        RowKind::Icon => "icon",
        RowKind::Keys => "keys",
        RowKind::Example => "example",
        RowKind::Secret => "secret",
        RowKind::Code => "code",
        RowKind::Tick => "tick",
        RowKind::Value => "value",
        RowKind::Buttons => "buttons",
        RowKind::Item => "item",
        RowKind::Cells => "cells",
        RowKind::Signs => "signs",
        RowKind::Note => "note",
        // Only Qt's version has these.
        RowKind::List | RowKind::Chips => "",
    };
    // Another field has models of its own.
    let old = old.filter(|o| o.id == id.as_str() && o.kind == kind);
    let cell = |c: &draw::Cell| {
        let draw::Cell { label, on, part, tip, enabled, made: _ } = c;
        ui::Cell { label: label.into(), on: *on, part: *part, tip: tip.into(), enabled: *enabled }
    };
    let badge = |b: &draw::Badge| {
        let draw::Badge { label, tone, tip, made: _ } = b;
        ui::Badge { label: label.into(), tone: match tone { Tone::Neutral => 0, Tone::Good => 1, Tone::Warning => 2 }, tip: tip.into() }
    };
    let look = |(n, all): (usize, &Vec<draw::Look>)| keep(old.and_then(|o| o.looks.row_data(n)).as_ref(), all.iter().map(small).collect());
    let (least, most, _) = *range;
    ui::Row {
        id: id.into(),
        kind: kind.into(),
        title: title.into(),
        help: help.into(),
        value: value.into(),
        hint: hint.into(),
        detail: detail.into(),
        icon: icon.into(),
        choices: reuse(old.map(|o| &o.choices), choices.iter().map(Into::into).collect()),
        choice: choice.into(),
        on: *on,
        enabled: *enabled,
        changed: *changed,
        bad: *bad,
        warns: *warns,
        unit: unit.into(),
        least: least as i32,
        most: i32::try_from(most).unwrap_or(i32::MAX),
        colour: colour(*c),
        cells: reuse(old.map(|o| &o.cells), cells.iter().map(cell).collect()),
        buttons: buttons(old.map(|o| &o.buttons), own),
        badges: reuse(old.map(|o| &o.badges), badges.iter().map(badge).collect()),
        looks: keep(old.map(|o| &o.looks), looks.iter().enumerate().map(look).collect()),
        tip: tip.into(),
        mono: *mono,
        wide: *wide,
        head: *head,
        fixed: *fixed,
        part: *part as i32,
        among: among.into(),
    }
}

fn side(s: &draw::Side) -> ui::Side {
    let draw::Side { title, detail, icon, header, colour: c, on, sign, tip, depth, fold, pinned, link: of, made: _ } = s;
    ui::Side {
        title: title.into(),
        detail: detail.into(),
        icon: icon.into(),
        header: *header,
        colour: colour(*c),
        coloured: c.is_some(),
        on: *on,
        sign: sign.into(),
        tip: tip.into(),
        depth: *depth,
        fold: match fold { Fold::None => 0, Fold::Closed => 1, Fold::Open => 2 },
        pinned: *pinned,
        link: link(*of),
    }
}

fn frame(old: ui::Frame, s: &draw::Frame, image: impl FnOnce(&Path) -> Option<Image>) -> ui::Frame {
    // `beside` and `over` are for the window that it is in.
    let draw::Frame {
        design, kind: _, over: _, id, title, width, height, info, side: list, side_width, side_tree, tabs: _, side_find: narrow, side_buttons, heading, rows,
        below: _, form: _, halves, find: seek, columns: cols, lines, line_height, zebra, table, log: _, heads, empty, resets, text, mono, icon, picture,
        status, bad, busy, bar: _, left, right, scroll_tick, scroll_line, focus_tick, focus, made: _
    } = s;
    let find = |f: &Option<draw::Find>| {
        f.as_ref().map_or_else(Default::default, |f| {
            let draw::Find { hint, text, made: _ } = f;
            (true, SharedString::from(hint), SharedString::from(text))
        })
    };
    let (side_find, side_hint, side_search) = find(narrow);
    let (has_find, find_hint, find_text) = find(seek);
    let image = picture.as_deref().and_then(image);
    // With a picture its first line is a name.
    let (empty_name, empty) = empty.split_once('\n').filter(|_| !icon.is_empty()).unwrap_or(("", empty));
    ui::Frame {
        id: id.into(),
        title: title.into(),
        width: *width,
        height: *height,
        info: info.into(),
        has_side: list.is_some(),
        side: reuse(Some(&old.side), list.iter().flatten().map(side).collect()),
        side_width: *side_width,
        side_tree: *side_tree,
        side_search,
        side_buttons: buttons(Some(&old.side_buttons), side_buttons),
        side_find,
        side_hint,
        heading: heading.into(),
        rows: reuse(Some(&old.rows), rows.iter().enumerate().map(|(n, r)| row(old.rows.row_data(n).as_ref(), r)).collect()),
        halves: *halves,
        find: has_find,
        find_hint,
        find_text,
        columns: columns(&old.columns, cols),
        lines: List::of(&old.lines, lines, line),
        line_height: *line_height,
        zebra: *zebra,
        table: *table,
        empty: empty.into(),
        empty_name: empty_name.into(),
        heads: *heads,
        resets: *resets,
        has_text: text.is_some(),
        text: text.as_deref().unwrap_or_default().into(),
        mono: *mono,
        icon: icon.into(),
        long: design.long,
        warns: design.warns,
        has_picture: image.is_some(),
        picture: image.unwrap_or_default(),
        status: status.into(),
        bad: *bad,
        busy: *busy,
        left: buttons(Some(&old.left), left),
        right: buttons(Some(&old.right), right),
        // The usual one, else the first that is no danger.
        start: right.iter().find(|b| b.usual && b.enabled).or_else(|| right.iter().chain(left).find(|b| b.enabled && b.kind != BtnKind::Danger)).map(|b| b.id.as_str()).unwrap_or_default().into(),
        scroll_tick: *scroll_tick,
        scroll_line: *scroll_line,
        focus_tick: *focus_tick,
        focus: focus.into(),
    }
}

fn tool(t: &draw::Tool) -> ui::Tool {
    let draw::Tool { id, label, icon, tip, shown, on, enabled, switches, opens, kind, place, made: _ } = t;
    ui::Tool {
        id: id.into(),
        label: label.into(),
        icon: icon.into(),
        tip: tip.into(),
        shown: *shown,
        on: *on,
        enabled: *enabled,
        switches: *switches,
        opens: *opens,
        kind: match kind { ToolKind::Button => "", ToolKind::Search => "search", ToolKind::Separator => "separator", ToolKind::Space => "space", ToolKind::Flexible => "flexible" }.into(),
        place: place.into(),
    }
}

fn place(p: &draw::Place) -> ui::Place {
    let draw::Place { title, detail, aside, icon, header, colour: c, tint, on, link: of, made: _ } = p;
    ui::Place {
        title: title.into(),
        detail: detail.into(),
        aside: aside.into(),
        icon: icon.into(),
        header: *header,
        colour: colour(c.or(*tint)),
        coloured: c.is_some(),
        tinted: tint.is_some(),
        on: *on,
        link: link(*of),
    }
}

fn job(old: Option<&ui::Job>, j: &draw::Job) -> ui::Job {
    let draw::Job { title, route, icon, status, stage: _, fraction, busy, bar, bad, buttons: own, made: _ } = j;
    ui::Job {
        title: title.into(),
        route: route.into(),
        icon: icon.into(),
        status: status.into(),
        fraction: *fraction,
        busy: *busy,
        bar: *bar,
        bad: *bad,
        buttons: buttons(old.map(|o| &o.buttons), own),
    }
}
