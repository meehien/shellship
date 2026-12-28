//! Edit in your editor. A server file is downloaded to a working copy
//! (`~/.cache/shellship/edit/<server>/<path>`), opened in the editor, and every
//! save is uploaded back. Before each upload ShellShip checks that the server
//! copy is still the one it downloaded; if someone else changed it, it asks.
//! Local files simply open in the editor. "Open in VS Code" opens a folder,
//! on servers through VS Code's Remote-SSH.
//!
//! The front end provides an [`EditUi`]: messages, the "changed on the
//! server" question, folder watching and the desktop's default application.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use shellship_core::transfer::{self, Options, Pool, Progress};

use crate::cmdline;
use crate::jobs::{self, Item, Op};
use crate::secrets::LocalFuture;
use crate::settings;
use crate::vfs::{Location, Server};

/// The answer when the server copy changed after it was opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    /// Upload ours anyway.
    Overwrite,
    /// Replace the working copy with the server's.
    UseServer,
    /// Neither, for now.
    Later,
}

/// What editing needs from the front end (all on the UI thread).
pub trait EditUi {
    /// A short message (a toast).
    fn toast(&self, text: &str);
    /// A server folder changed: reload tabs showing it.
    fn refresh(&self, folder: &Location);
    /// `name` changed on `server` since it was opened: what now?
    fn ask_changed(&self, name: String, server: String) -> LocalFuture<Changed>;
    /// The size of a file, if a list shows it.
    fn size_of(&self, _file: &Location) -> Option<u64> {
        None
    }
    /// `what` (a name, or how many files) has so many bytes on a server, and all of it is downloaded before it opens: yes or no.
    fn ask_large(&self, what: String, size: u64) -> LocalFuture<bool>;
    /// Call `changed(file name)` when a file in `dir` is written, created,
    /// moved in or renamed. Watching lasts while the returned handle lives.
    fn watch_dir(&self, dir: &Path, changed: Box<dyn Fn(&OsStr)>) -> Option<Box<dyn std::any::Any>>;
    /// Open a local file with the desktop's default application for its type.
    fn open_default(&self, path: &Path);
}

pub(crate) const EDITOR_HELP: &str = if cfg!(windows) {
    "{file} is one file, {files} all that are selected. An editor in a terminal needs one: wt nvim {file}"
} else if cfg!(target_os = "macos") {
    "{file} is one file, {files} all that are selected. An editor in a terminal needs one: wezterm start nvim {file}"
} else {
    "{file} is one file, {files} all that are selected. An editor in a terminal needs one: konsole -e nvim {file}"
};

/// The line with a place for the files.
pub(crate) fn with_file(line: &str) -> String {
    if line.contains("{file}") || line.contains("{files}") || line.contains("{path}") { line.into() } else { format!("{line} {{files}}") }
}

/// The editor for a file: the first of the user's list whose types match, the
/// one from the settings, VS Code if installed, the computer's editor for text,
/// or None (the desktop's default application).
fn editor_for(name: &str) -> Option<String> {
    let own = crate::commands::all(crate::commands::List::Editors).into_iter().find(|e| crate::quickopen::matches(&e.title, name)).map(|e| e.line);
    own.or_else(|| Some(settings::peek(|s| if is_own(&s.editor) { s.editor.clone() } else { ready_editor() })).filter(|l| !l.is_empty())).map(|l| with_file(&l))
}

/// A command line from the settings is the user's own.
pub(crate) fn is_own(line: &str) -> bool {
    !line.trim().is_empty() && line.trim() != "auto"
}

/// VS Code or what is built from it, as a command.
fn vscode() -> Option<&'static str> {
    ["code", "codium", "code-oss"].into_iter().find(|c| crate::util::find_program(c).is_some())
}

/// What opens something in VS Code. On macOS it starts as from the Finder: its own command would hand on the
/// environment of ShellShip, and VS Code then leaves out that of the user's shell.
fn in_vscode(what: &str) -> String {
    const APP: &str = "Visual Studio Code";
    if cfg!(target_os = "macos") && Path::new(&format!("/Applications/{APP}.app")).is_dir() {
        return format!("open -a \"{APP}\" {what}");
    }
    vscode().map(|c| format!("{c} {what}")).unwrap_or_default()
}

// The lines that ShellShip has for this computer, or "".

pub(crate) fn ready_editor() -> String {
    Some(in_vscode("{files}")).filter(|l| !l.is_empty()).unwrap_or_else(|| crate::programs::text_editor().into())
}
pub(crate) fn ready_folder() -> String {
    in_vscode("{dir}")
}
pub(crate) fn ready_server_folder() -> String {
    vscode().map(|c| format!("{c} --folder-uri {{uri}}")).unwrap_or_default()
}

/// What starts for an example, or why nothing can.
pub(crate) fn example() -> String {
    match editor_for("") {
        Some(l) => cmdline::arguments(&l, &cmdline::example(false)).map_or_else(|e| e, |a| cmdline::shown(&a)),
        None => "The default application for the type of the file".into(),
    }
}

/// What opens a file: the editor from Settings > Editor and Terminal, or the desktop's
/// default application for its type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum With {
    Editor,
    DefaultApp,
    /// The program from the settings that compares two files.
    Compare,
    /// One that the user has chosen (programs.rs), in a terminal if it needs one.
    Program { line: String, terminal: bool },
}

/// What compares two files: from the settings, or the first that is installed.
fn comparer() -> Option<String> {
    Some(settings::peek(|s| if is_own(&s.compare) { with_file(&s.compare) } else { ready_comparer() })).filter(|l| !l.is_empty())
}

pub(crate) fn ready_comparer() -> String {
    let known = ["meld", "WinMergeU", "kdiff3", "kompare", "bcompare", "code --diff", "codium --diff", "code-oss --diff"];
    known.into_iter().find(|l| crate::util::find_program(l.split(' ').next().unwrap_or(l)).is_some()).map(with_file).unwrap_or_default()
}

/// The two files to compare: both of `here`, or one of `here` with the one
/// selected in the other pane or, if none is, the one that has the same name
/// there. All of them are files.
pub fn pair(here: &[Location], there: &[Location], same_name: impl Fn(&str) -> Option<Location>) -> Result<Vec<Location>, &'static str> {
    match (here, there) {
        ([a, b], _) => Ok(vec![a.clone(), b.clone()]),
        ([a], [b]) => Ok(vec![a.clone(), b.clone()]),
        ([a], []) if let Some(b) = same_name(&a.name()) => Ok(vec![a.clone(), b]),
        _ => Err("Select two files to compare, or one in each pane"),
    }
}

/// A file to open, and what it is a copy of.
struct Opened {
    local: PathBuf,
    place: Location,
}

fn launch(ui: &Rc<dyn EditUi>, files: Vec<Opened>, with: With) {
    let mut starts: Vec<(Option<String>, Vec<Opened>)> = Vec::new();
    for f in files {
        let line = match &with {
            With::Editor => editor_for(&f.place.name()),
            With::Compare => comparer(),
            With::DefaultApp => None,
            With::Program { line, .. } => Some(line.clone()),
        };
        // One start for all files, where the line has room for them.
        match starts.iter_mut().find(|(l, _)| *l == line && line.as_ref().is_some_and(|l| l.contains("{files}"))) {
            Some((_, all)) => all.push(f),
            None => starts.push((line, vec![f])),
        }
    }
    for (line, files) in starts {
        let Some(line) = line else {
            if with == With::Compare {
                return ui.toast("No program to compare files was found. Choose one in Settings, Editor and Terminal");
            }
            files.iter().for_each(|f| ui.open_default(&f.local));
            continue;
        };
        let (ui, terminal) = (ui.clone(), matches!(with, With::Program { terminal: true, .. }));
        crate::exec::spawn_local(async move {
            if let Err(e) = start(&line, &files, terminal).await {
                ui.toast(&e);
            }
        });
    }
}

async fn start(line: &str, files: &[Opened], terminal: bool) -> Result<(), String> {
    let Some(first) = files.first() else { return Ok(()) };
    let mut v = crate::commands::for_place(&first.place)?;
    if let Some(server) = first.place.server().filter(|_| cmdline::needs_login(line)) {
        crate::commands::add_login(&mut v, server, crate::rt::run(crate::sshconfig::resolve(crate::conn::target_for(server))).await)?;
    }
    v.files = files.iter().map(|f| f.local.display().to_string()).collect();
    v.dir = first.local.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let argv = cmdline::arguments(line, &v).map_err(|e| format!("The command for the file: {e}"))?;
    if terminal && crate::util::find_program(&argv[0]).is_some() {
        return crate::terminal::run(&v.dir, argv);
    }
    crate::util::start(&argv, None)
}

/// Open files with the editor or the default application. A server file is
/// downloaded to a working copy first, and saves are uploaded either way.
pub fn open(ui: &Rc<dyn EditUi>, files: Vec<Location>, with: With) {
    let ui = ui.clone();
    crate::exec::spawn_local(async move {
        if !may_download(&ui, &files).await {
            return;
        }
        let mut ready = Vec::new();
        for place in files {
            match &place {
                Location::Local(p) => ready.push(Opened { local: p.clone(), place }),
                Location::Remote { server, path } => match session(&ui, server, path).await {
                    Ok(s) => ready.push(Opened { local: s.local.clone(), place }),
                    // The user has stopped it.
                    Err(e) if e.is_empty() => {}
                    Err(e) => ui.toast(&format!("Can't download “{}”: {e}", place.name())),
                },
            }
        }
        launch(&ui, ready, with);
    });
}

/// The working copy of a server's file, for a command on this computer.
pub(crate) async fn copy_here(ui: &Rc<dyn EditUi>, place: &Location, is_dir: bool) -> Result<String, String> {
    let Location::Remote { server, path } = place else { return Err("not on a server".into()) };
    if is_dir {
        return Err(format!("“{}” is a folder on the server. {{path}} is its path there", place.name()));
    }
    if !may_download(ui, std::slice::from_ref(place)).await {
        return Err(format!("“{}” was not downloaded", place.name()));
    }
    let s = session(ui, server, path).await.map_err(|e| format!("can't download “{}”: {e}", place.name()))?;
    Ok(s.local.display().to_string())
}

// ---- remote editing ---------------------------------------------------------------------

struct Session {
    server: Server,
    remote: String,
    local: PathBuf,
    /// The server copy we last downloaded or uploaded: (mtime, size).
    baseline: Cell<(Option<u32>, Option<u64>)>,
    /// The content last synced, so saves without changes are skipped.
    synced: Cell<Option<Mark>>,
    busy: Cell<bool>,
    again: Cell<bool>,
    _watch: RefCell<Option<Box<dyn std::any::Any>>>,
}

thread_local! {
    static SESSIONS: RefCell<HashMap<(Server, String), Rc<Session>>> = RefCell::new(HashMap::new());
}

pub fn working_copy(server: &Server, remote: &str) -> PathBuf {
    crate::util::server_copy("edit", &server.label(), remote)
}

/// Files from this size on are among the transfers while they come and go, and are never read only to see whether they have changed.
const LARGE: u64 = 20 << 20;

/// What tells one content from another: the size, and the hash of a small file or the time of a large one.
type Mark = (u64, u64);

fn mark_now(p: &Path) -> Option<Mark> {
    let m = p.metadata().ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if m.len() < LARGE { std::fs::read(p).ok()?.hash(&mut h) } else { m.modified().ok()?.hash(&mut h) }
    Some((m.len(), h.finish()))
}

async fn mark(p: &Path) -> Option<Mark> {
    let p = p.to_path_buf();
    crate::rt::blocking(move || mark_now(&p)).await
}

thread_local! {
    /// Those that are being downloaded for the first time.
    static COMING: RefCell<HashSet<PathBuf>> = RefCell::default();
}

/// There is room for these files here, and the user knows how much will be downloaded.
async fn may_download(ui: &Rc<dyn EditUi>, files: &[Location]) -> bool {
    let (mut size, mut names) = (0, Vec::new());
    for place in files {
        let Location::Remote { server, path } = place else { continue };
        if SESSIONS.with(|m| m.borrow().get(&(server.clone(), path.clone())).is_some_and(|s| s.local.exists())) {
            continue;
        }
        names.push(place.name());
        size += match ui.size_of(place) {
            Some(n) => n,
            None => {
                // What goes wrong here is said when it is downloaded.
                let Ok(conn) = crate::conn::get(server).await else { continue };
                let path = path.clone();
                crate::rt::run(async move { conn.session.stat(&path).await }).await.ok().and_then(|a| a.size).unwrap_or(0)
            }
        };
    }
    if size < LARGE {
        return true;
    }
    let what = if let [one] = names.as_slice() { format!("“{one}”") } else { format!("{} files", names.len()) };
    if crate::vfs::free_space(&Location::Local(shellship_core::os::cache_dir())).await.is_some_and(|free| size > free) {
        ui.toast(&format!("There is no room on this computer for {what} ({})", crate::fmt::human_size(size)));
        return false;
    }
    let from = u64::from(crate::settings::peek(|s| s.confirm_large)) * 1_000_000;
    from == 0 || size < from || ui.ask_large(what, size).await
}

/// Copy a file from the server or to it. A large one is among the transfers. The error is empty if the user has stopped it there.
async fn carry(conn: &std::sync::Arc<crate::conn::Conn>, from: Location, to: &Location, size: u64, o: Options) -> anyhow::Result<()> {
    if size >= LARGE {
        let item = Item { target_name: to.name(), src: from, is_dir: false, size };
        let ended = jobs::quietly(Op::Copy, vec![item], to.parent(), false, shellship_core::rules::Rules::default()).await;
        return match ended.why {
            None => Ok(()),
            Some(_) if ended.stopped => Err(anyhow::anyhow!("")),
            Some(why) => Err(anyhow::anyhow!(why)),
        };
    }
    let (master, to) = (conn.master.clone(), to.clone());
    crate::rt::run(async move {
        let pool = Pool::open(master, 1).await?;
        let progress = std::sync::Arc::new(Progress::default());
        match (&from, &to) {
            (Location::Remote { path, .. }, Location::Local(p)) => transfer::get_file(&pool, path, p, &o, &progress).await.map(drop),
            (Location::Local(p), Location::Remote { path, .. }) => transfer::put_file(&pool, p, path, &o, &progress).await.map(drop),
            _ => Ok(()),
        }
    })
    .await
}

/// At quit: large copies without changes would only take room. They come again with the next opening.
pub fn quit() {
    for s in SESSIONS.take().into_values() {
        let size = s.local.metadata().map_or(0, |m| m.len());
        if size >= LARGE && !s.busy.get() && mark_now(&s.local) == s.synced.get() {
            let _ = std::fs::remove_file(&s.local);
        }
    }
}

/// Get the server's version again when only that one has changed, or when the copy is gone.
async fn refresh(ui: &Rc<dyn EditUi>, s: &Rc<Session>) -> anyhow::Result<()> {
    if s.busy.replace(true) {
        return Ok(());
    }
    let here = mark(&s.local).await;
    let got = if here.is_none() || here == s.synced.get() { renew(s, here.is_none()).await } else { Ok(()) };
    free(ui, s);
    // A copy that is here opens also when the server does not answer.
    if here.is_none() { got } else { Ok(()) }
}

async fn renew(s: &Session, gone: bool) -> anyhow::Result<()> {
    let conn = crate::conn::get(&s.server).await.map_err(anyhow::Error::msg)?;
    let new = version(&conn, &s.remote).await?;
    if gone || new != s.baseline.get() {
        fetch(&conn, s, new.1).await?;
        s.baseline.set(new);
        s.synced.set(mark(&s.local).await);
    }
    Ok(())
}

/// It is not busy any more. What was saved meanwhile is uploaded.
fn free(ui: &Rc<dyn EditUi>, s: &Rc<Session>) {
    s.busy.set(false);
    if s.again.replace(false) {
        upload(ui, s);
    }
}

/// How much the copies of server files take that can go, and with `clear` they are gone. A copy with changes that the server does not
/// have stays. The folders of those that were opened stay as well: an editor can still save there, and this is uploaded as before.
pub async fn cache(ui: &Rc<dyn EditUi>, clear: bool) -> u64 {
    let folder = |p: &Path| p.parent().map(Path::to_path_buf);
    let all: Vec<_> = SESSIONS.with(|m| m.borrow().values().cloned().collect());
    let (mine, busy): (Vec<_>, Vec<_>) = all.into_iter().partition(|s| !s.busy.replace(true));
    let coming: Vec<_> = COMING.with(|c| c.borrow().iter().cloned().collect());
    let mut held: HashSet<PathBuf> = coming.iter().chain(busy.iter().map(|s| &s.local)).filter_map(|p| folder(p)).collect();
    let opened: HashSet<PathBuf> = held.iter().cloned().chain(mine.iter().filter_map(|s| folder(&s.local))).collect();
    let synced: Vec<_> = mine.iter().map(|s| (s.local.clone(), s.synced.get())).collect();
    let size = crate::rt::blocking(move || {
        held.extend(synced.iter().filter(|(p, synced)| p.exists() && mark_now(p) != *synced).map(|(p, _)| p.clone()));
        ["edit", "preview"].iter().map(|kind| sweep(&crate::util::cache_dir().join("shellship").join(kind), &held, &opened, clear)).sum()
    });
    let size = size.await;
    mine.iter().for_each(|s| free(ui, s));
    size
}

/// The bytes of the files below `dir`, without the `held` ones and those that lie in a `held` folder.
fn sweep(dir: &Path, held: &HashSet<PathBuf>, opened: &HashSet<PathBuf>, clear: bool) -> u64 {
    let mut size = 0;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            size += sweep(&e.path(), held, opened, clear);
        } else if !held.contains(dir) && !held.contains(&e.path()) {
            let n = e.metadata().map_or(0, |m| m.len());
            if !clear || std::fs::remove_file(e.path()).is_ok() {
                size += n;
            }
        }
    }
    if clear && !opened.contains(dir) {
        // Only an empty one goes.
        let _ = std::fs::remove_dir(dir);
    }
    size
}

type Version = (Option<u32>, Option<u64>);

async fn version(conn: &std::sync::Arc<crate::conn::Conn>, remote: &str) -> anyhow::Result<Version> {
    let (c, r) = (conn.clone(), remote.to_string());
    crate::rt::run(async move { c.session.stat(&r).await.map(|a| (a.mtime, a.size)) }).await.map_err(Into::into)
}

/// Get the server's version, which has this size.
async fn fetch(conn: &std::sync::Arc<crate::conn::Conn>, s: &Session, size: Option<u64>) -> anyhow::Result<()> {
    carry(conn, s.place(), &Location::Local(s.local.clone()), size.unwrap_or(0), Options::default()).await
}

impl Session {
    fn place(&self) -> Location {
        Location::Remote { server: self.server.clone(), path: self.remote.clone() }
    }
}

/// The file's working copy, which is watched from now on.
async fn session(ui: &Rc<dyn EditUi>, server: &Server, remote: &str) -> Result<Rc<Session>, String> {
    let key = (server.clone(), remote.to_string());
    if let Some(s) = SESSIONS.with(|m| m.borrow().get(&key).cloned()) {
        return refresh(ui, &s).await.map(|()| s).map_err(|e| format!("{e:#}"));
    }
    let local = working_copy(server, remote);
    if !COMING.with(|c| c.borrow_mut().insert(local.clone())) {
        return Err("it is on its way already".into());
    }
    let first = first(server, remote, &local).await;
    COMING.with(|c| c.borrow_mut().remove(&local));
    let session = Rc::new(first.map_err(|e| format!("{e:#}"))?);
    watch(ui, &session);
    SESSIONS.with(|m| m.borrow_mut().insert(key, session.clone()));
    Ok(session)
}

/// Download it for the first time.
async fn first(server: &Server, remote: &str, local: &Path) -> anyhow::Result<Session> {
    let conn = crate::conn::get(server).await.map_err(anyhow::Error::msg)?;
    let l = local.to_path_buf();
    crate::rt::blocking(move || crate::util::make_copy_dir(&l)).await?;
    let baseline = version(&conn, remote).await?;
    let s = Session { server: server.clone(), remote: remote.into(), local: local.into(), baseline: Cell::new(baseline), synced: Cell::new(None), busy: Cell::new(false), again: Cell::new(false), _watch: RefCell::new(None) };
    fetch(&conn, &s, baseline.1).await?;
    s.synced.set(mark(local).await);
    Ok(s)
}

/// Watch the working copy's folder (editors often save by replacing the file).
fn watch(ui: &Rc<dyn EditUi>, s: &Rc<Session>) {
    let Some(dir) = s.local.parent() else { return };
    let name = s.local.file_name().map(|n| n.to_os_string());
    let (weak, weak_ui) = (Rc::downgrade(s), Rc::downgrade(ui));
    let pending = Rc::new(Cell::new(false));
    let handle = ui.watch_dir(
        dir,
        Box::new(move |changed| {
            if Some(changed) != name.as_deref() || pending.replace(true) {
                return;
            }
            let (weak, weak_ui, pending) = (weak.clone(), weak_ui.clone(), pending.clone());
            // Wait for the editor to finish writing.
            crate::exec::after(Duration::from_millis(600), move || {
                pending.set(false);
                if let (Some(s), Some(ui)) = (weak.upgrade(), weak_ui.upgrade())
                    && crate::options::on_server(Some(&s.server), "upload-on-save") {
                        upload(&ui, &s);
                    }
            });
        }),
    );
    s._watch.replace(handle);
}

fn upload(ui: &Rc<dyn EditUi>, s: &Rc<Session>) {
    if s.busy.replace(true) {
        s.again.set(true);
        return;
    }
    let (ui, s) = (ui.clone(), s.clone());
    crate::exec::spawn_local(async move {
        sync(&ui, &s).await;
        free(&ui, &s);
    });
}

/// Bring a save to the server, also over a connection that breaks.
async fn sync(ui: &Rc<dyn EditUi>, s: &Rc<Session>) {
    let name = s.place().name();
    let (mut attempt, mut sent) = (0, None);
    loop {
        let Err(e) = sync_once(ui, s, &name, &mut sent).await else { return };
        // The connection died, or there was none.
        let lost = crate::conn::check(&s.server) || transfer::has_lost(&e) || shellship_core::sftp::says_lost(&format!("{e:#}"));
        if !lost || attempt >= crate::settings::get().transfer_retries {
            let why = format!("{e:#}");
            ui.toast(&if why.is_empty() { format!("“{name}” is saved here, but not uploaded") } else { format!("Not uploaded: {why}") });
            return;
        }
        if attempt == 0 {
            ui.toast(&format!("“{name}” is saved here, and uploaded when {} answers", s.server.label()));
        }
        attempt += 1;
        crate::exec::sleep(crate::jobs::before_next(attempt)).await;
    }
}

/// `sent`: what the last try may have uploaded without hearing so.
async fn sync_once(ui: &Rc<dyn EditUi>, s: &Rc<Session>, name: &str, sent: &mut Option<Mark>) -> anyhow::Result<()> {
    let Some(hash) = mark(&s.local).await else { return Ok(()) };
    if Some(hash) == s.synced.get() {
        return Ok(());
    }
    let conn = crate::conn::get(&s.server).await.map_err(anyhow::Error::msg)?;
    // Has the server copy changed since we downloaded it?
    let (c, r) = (conn.clone(), s.remote.clone());
    let now = crate::rt::run(async move {
        match c.session.stat(&r).await {
            Ok(a) => Ok(Some((a.mtime, a.size))),
            Err(e) if transfer::has_lost(&e) => Err(e),
            Err(_) => Ok(None),
        }
    });
    let now = now.await?;
    if let Some(now) = now
        && now != s.baseline.get()
        && !(if let Some(sent) = *sent { is_version(&conn, s, now.1, sent).await? } else { false })
    {
        match ui.ask_changed(name.to_string(), s.server.label()).await {
            Changed::Overwrite => {}
            Changed::UseServer => {
                let new = version(&conn, &s.remote).await?;
                fetch(&conn, s, new.1).await?;
                s.baseline.set(new);
                s.synced.set(mark(&s.local).await);
                ui.toast(&format!("Reloaded “{name}” from the server"));
                return Ok(());
            }
            Changed::Later => return Ok(()),
        }
    }
    // Keep the server file's permissions: upload without preserving local ones.
    let o = Options { preserve: false, temporary: crate::options::on_server(Some(&s.server), "temporary-names"), ..Options::default() };
    *sent = Some(hash);
    carry(&conn, Location::Local(s.local.clone()), &s.place(), hash.0, o).await?;
    s.baseline.set(version(&conn, &s.remote).await?);
    s.synced.set(Some(hash));
    ui.toast(&format!("Saved “{name}” to {}", s.server.label()));
    if let Some(parent) = s.place().parent() {
        ui.refresh(&parent);
    }
    Ok(())
}

/// Is the server's version, of this size, the one with this mark? Of a large file only the size says it.
async fn is_version(conn: &std::sync::Arc<crate::conn::Conn>, s: &Session, size: Option<u64>, sent: Mark) -> anyhow::Result<bool> {
    if size != Some(sent.0) || sent.0 >= LARGE {
        return Ok(size == Some(sent.0));
    }
    let folder = shellship_core::private::new_temp_dir("shellship-compare")?;
    let copy = folder.join("copy");
    let got = carry(conn, s.place(), &Location::Local(copy.clone()), sent.0, Options::default()).await;
    let same = mark(&copy).await == Some(sent);
    let _ = std::fs::remove_dir_all(&folder);
    got.map(|()| same)
}

// ---- open a folder in VS Code ---------------------------------------------------------

/// Hex form of `{"hostName":…,"user":…,"port":…}`, for hosts that need a
/// port or user VS Code can't take from ~/.ssh/config.
pub fn remote_authority(server: &Server) -> String {
    match server.port {
        None => format!("ssh-remote+{}", server.host),
        Some(port) => {
            let (user, host) = match server.host.split_once('@') {
                Some((u, h)) => (Some(u), h),
                None => (None, server.host.as_str()),
            };
            let mut json = format!("{{\"hostName\":\"{host}\",\"port\":{port}");
            if let Some(u) = user {
                json.push_str(&format!(",\"user\":\"{u}\""));
            }
            json.push('}');
            format!("ssh-remote+{}", json.bytes().map(|b| format!("{b:02x}")).collect::<String>())
        }
    }
}

/// "Open in VS Code": the current folder; on servers with Remote-SSH.
pub fn open_folder_in_vscode(loc: &Location) -> Result<(), String> {
    let argv = folder_command(loc)?;
    crate::util::start(&argv, None)
}

fn folder_command(loc: &Location) -> Result<Vec<String>, String> {
    let (own, ready): (_, fn() -> String) = match loc {
        Location::Local(_) => (settings::peek(|s| s.vscode.clone()), ready_folder),
        Location::Remote { .. } => (settings::peek(|s| s.vscode_server.clone()), ready_server_folder),
    };
    let line = if is_own(&own) { own } else { ready() };
    if line.is_empty() {
        return Err("VS Code was not found. Enter its command in Settings, Editor and Terminal".into());
    }
    let mut v = crate::commands::for_place(loc)?;
    v.uri = match loc {
        Location::Local(_) => loc.uri(),
        Location::Remote { server, path } => format!("vscode-remote://{}{path}", remote_authority(server)),
    };
    let needed = if loc.server().is_some() { ["{uri}", "{path}"] } else { ["{dir}", "{uri}"] };
    let line = if needed.iter().any(|n| cmdline::has(&line, n)) { line } else { format!("{line} {}", needed[0]) };
    cmdline::arguments(&line, &v).map_err(|e| format!("The command for VS Code: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_from_the_cache() {
        let root = shellship_core::private::new_temp_dir("shellship-cache").unwrap();
        let at = |p: &str| root.join(p);
        for (file, size) in [("a/old/one", 10), ("a/changed/two", 20), ("a/changed/beside", 5), ("a/busy/coming", 7), ("a/changed/below/three", 30), ("b/opened/four", 40)] {
            std::fs::create_dir_all(at(file).parent().unwrap()).unwrap();
            std::fs::write(at(file), vec![0; size]).unwrap();
        }
        let (held, opened) = (HashSet::from([at("a/changed/two"), at("a/busy")]), HashSet::from([at("a/changed"), at("a/busy"), at("b/opened")]));
        assert_eq!((sweep(&root, &held, &opened, false), at("a/old/one").exists()), (85, true), "only counted");
        assert_eq!(sweep(&root, &held, &opened, true), 85);
        assert!(at("a/changed/two").exists() && at("a/busy/coming").exists() && !at("a/changed/beside").exists() && !at("a/changed/below").exists() && !at("a/old").exists());
        assert!(at("b/opened").exists() && !at("b/opened/four").exists(), "an editor can still save there");
        assert_eq!(sweep(&root, &HashSet::new(), &HashSet::new(), true), 27);
        assert!(!root.exists());
    }

    #[test]
    fn authorities() {
        assert_eq!(remote_authority(&Server::new("prod-web")), "ssh-remote+prod-web");
        let s = Server { host: "deploy@10.0.0.5".into(), port: Some(2222) };
        let hex = remote_authority(&s);
        let json: Vec<u8> = (0..hex.len() - 11).step_by(2).map(|i| u8::from_str_radix(&hex[11 + i..13 + i], 16).unwrap()).collect();
        assert_eq!(String::from_utf8(json).unwrap(), r#"{"hostName":"10.0.0.5","port":2222,"user":"deploy"}"#);
    }

    #[test]
    fn folders_in_vscode() {
        crate::options::tests::in_a_file(|_| {
            use crate::options::{get, set};
            let there = Location::Remote { server: Server::new("web"), path: "/srv/a b".into() };
            let here = Location::Local(if cfg!(windows) { r"C:\a b" } else { "/a b" }.into());
            // An option of the user's own, and the folder where the line does not name it.
            set("vscode-command", "code --profile Work {dir}").unwrap();
            assert_eq!(folder_command(&here).unwrap(), ["code", "--profile", "Work", if cfg!(windows) { r"C:\a b" } else { "/a b" }]);
            set("vscode-server-command", "code -n --folder-uri {uri}").unwrap();
            assert_eq!(folder_command(&there).unwrap(), ["code", "-n", "--folder-uri", "vscode-remote://ssh-remote+web/srv/a b"]);
            set("vscode-server-command", "code --folder-uri").unwrap();
            assert_eq!(folder_command(&there).unwrap()[2], "vscode-remote://ssh-remote+web/srv/a b");
            settings::forget();
            assert_eq!(get("vscode-command").unwrap(), "code --profile Work {dir}");
            // An empty line is the ready one again.
            for id in ["editor", "compare-command", "vscode-command", "vscode-server-command"] {
                set(id, "x {files}").unwrap();
                set(id, "").unwrap();
                assert!(!crate::options::row_of(id).unwrap().changed, "{id}");
            }
            assert_eq!(settings::peek(|s| s.vscode.clone()), "auto");
        });
    }

    #[test]
    fn working_copies() {
        let p = working_copy(&Server::new("prod"), "/var/www/app/index.php");
        assert!(p.ends_with("shellship/edit/prod/var/www/app/index.php"));
    }
}
