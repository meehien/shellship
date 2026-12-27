//! Files that are dragged into the window, and out of it into another program.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use shellship_ui::system::Gift;
use shellship_ui::user;
use slint::platform::{PointerEventButton, WindowEvent, duration_until_next_timer_update, update_timers_and_animations};
use slint::winit_030::winit::raw_window_handle::HasWindowHandle;
use slint::{ComponentHandle, LogicalPosition};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, ScreenToClient, SelectObject};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_FLAGS_AND_ATTRIBUTES};
use windows::Win32::System::Com::StructuredStorage::StgCreateDocfile;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_SHIFT, MODIFIERKEYS_FLAGS};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_LBUTTON};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HRESULT, HSTRING, PCWSTR, Result, implement};

thread_local! {
    /// What is dragged is ours, and can come back to our window.
    static OURS: Cell<bool> = const { Cell::new(false) };
}

fn fault(code: HRESULT) -> windows::core::Error {
    code.into()
}

// ---- names ------------------------------------------------------------------------------------------

/// A name that Windows can have for one file: another program or a server chose it.
fn mend(name: &str) -> String {
    let name: String = name.chars().map(|c| if c < ' ' || "<>:\"|?*\\/".contains(c) { '_' } else { c }).collect();
    let name = name.trim_end_matches(['.', ' ']);
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    let numbered = |d: &str| stem.strip_prefix(d).is_some_and(|n| n.chars().count() == 1 && n.chars().all(char::is_numeric));
    let device = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT");
    if name.is_empty() || device { format!("_{name}") } else { name.into() }
}

/// The place below a folder that another program names. None: it would be outside.
fn below(name: &str) -> Option<PathBuf> {
    name.trim_end_matches(['\\', '/']).split(['\\', '/']).map(|part| (!["", ".", ".."].contains(&part)).then(|| mend(part))).collect()
}

/// The name, or one with a number if it is taken. Windows does not tell large letters from small ones.
fn untaken(name: &str, taken: &mut HashSet<String>) -> String {
    let (stem, end) = name.rfind('.').filter(|n| *n > 0).map_or((name, ""), |n| name.split_at(n));
    std::iter::once(name.to_string()).chain((2..).map(|n| format!("{stem} ({n}){end}"))).find(|n| taken.insert(n.to_lowercase())).expect("numbers do not end")
}

// ---- files for a while ----------------------------------------------------------------------------------

/// Each drag that needs files of its own gets a new folder in the folder of this program run.
fn place() -> io::Result<PathBuf> {
    static OWN: OnceLock<Option<(PathBuf, File)>> = OnceLock::new();
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let own = OWN.get_or_init(|| {
        let name = |n| std::env::temp_dir().join(format!("{KEPT}{}-{n}", std::process::id()));
        // Never one that is there: somebody else could have put something into it.
        let new = (0..1000).map(name).find(|p| fs::create_dir(p).is_ok())?;
        // Nobody can delete it while the program runs.
        let lock = File::options().write(true).create_new(true).share_mode(0).open(new.join(LOCK)).ok()?;
        Some((new, lock))
    });
    let (own, _) = own.as_ref().ok_or(io::ErrorKind::PermissionDenied)?;
    Ok(own.join(NEXT.fetch_add(1, Ordering::Relaxed).to_string()))
}

const KEPT: &str = "ShellShip-";
const LOCK: &str = "lock";

/// Remove what earlier runs have left. A program that got only the names of files can still read them, so they stay for a day.
pub fn tidy() {
    std::thread::spawn(|| tidy_in(&std::env::temp_dir(), Duration::from_secs(24 * 3600)));
}

fn tidy_in(temp: &Path, age: Duration) {
    for e in fs::read_dir(temp).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(KEPT)) {
        let lock = e.path().join(LOCK);
        let old = fs::metadata(&lock).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d >= age));
        if old && fs::remove_file(&lock).is_ok() {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

/// A second name for the files where that is possible: it takes no space.
fn link(from: &Path, to: &Path) -> io::Result<()> {
    if !from.is_dir() {
        return fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(drop));
    }
    fs::create_dir(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        if !e.file_type()?.is_symlink() {
            link(&e.path(), &to.join(e.file_name()))?;
        }
    }
    Ok(())
}

/// Programs that unpack or load files for a drag delete them when it has ended, but our transfer only begins then.
fn keep(files: &[PathBuf]) -> Option<Vec<PathBuf>> {
    let temp = std::env::temp_dir().canonicalize().ok()?;
    if !files.iter().all(|f| f.canonicalize().is_ok_and(|f| f.starts_with(&temp))) {
        return None;
    }
    let to = place().ok()?;
    fs::create_dir(&to).ok()?;
    let mut taken = HashSet::new();
    let kept: Option<Vec<_>> = files.iter().map(|f| {
        let new = to.join(untaken(&f.file_name()?.to_string_lossy(), &mut taken));
        link(f, &new).ok().map(|()| new)
    }).collect();
    if kept.is_none() {
        let _ = fs::remove_dir_all(to);
    }
    kept
}

// ---- data of a drag ----------------------------------------------------------------------------------------

fn kind(name: PCWSTR) -> u16 {
    // SAFETY: the name ends with 0.
    unsafe { RegisterClipboardFormatW(name) as u16 }
}

fn form(kind: u16, medium: TYMED, n: i32) -> FORMATETC {
    FORMATETC { cfFormat: kind, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: n, tymed: medium.0 as u32 }
}

fn has(data: &IDataObject, form: &FORMATETC) -> bool {
    // SAFETY: it reads only `form`.
    unsafe { data.QueryGetData(form) == S_OK }
}

/// Data that is freed at the end.
struct Got(STGMEDIUM);

impl Got {
    fn from(data: &IDataObject, form: &FORMATETC) -> Result<Got> {
        // SAFETY: what comes is ours, and is given back once.
        unsafe { data.GetData(form).map(Got) }
    }

    fn bytes(&self) -> Vec<u8> {
        if self.0.tymed != TYMED_HGLOBAL.0 as u32 {
            return Vec::new();
        }
        // SAFETY: the memory has the size that Windows says, and stays while `self` does.
        unsafe {
            let p = GlobalLock(self.0.u.hGlobal).cast::<u8>();
            if p.is_null() {
                return Vec::new();
            }
            let all = std::slice::from_raw_parts(p, GlobalSize(self.0.u.hGlobal)).to_vec();
            let _ = GlobalUnlock(self.0.u.hGlobal);
            all
        }
    }
}

impl Drop for Got {
    fn drop(&mut self) {
        // SAFETY: it is not used after this.
        unsafe { ReleaseStgMedium(&mut self.0) };
    }
}

fn medium(bytes: &[u8]) -> Result<STGMEDIUM> {
    // SAFETY: the memory is as large as what is written. It belongs to the one who gets it.
    unsafe {
        let m = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let p = GlobalLock(m).cast::<u8>();
        if p.is_null() {
            return Err(fault(E_OUTOFMEMORY));
        }
        p.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        let _ = GlobalUnlock(m);
        Ok(STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: m }, pUnkForRelease: std::mem::ManuallyDrop::new(None) })
    }
}

/// Paths as CF_HDROP has them.
fn list(paths: &[PathBuf]) -> Vec<u8> {
    let head = DROPFILES { pFiles: size_of::<DROPFILES>() as u32, fWide: true.into(), ..Default::default() };
    // SAFETY: a structure of numbers, without gaps.
    let mut all = unsafe { std::slice::from_raw_parts((&raw const head).cast::<u8>(), size_of::<DROPFILES>()) }.to_vec();
    for p in paths {
        all.extend(p.as_os_str().encode_wide().chain([0]).flat_map(u16::to_le_bytes));
    }
    all.extend([0, 0]);
    all
}

fn listed(data: &IDataObject) -> Vec<PathBuf> {
    let Ok(got) = Got::from(data, &form(CF_HDROP.0, TYMED_HGLOBAL, -1)) else { return Vec::new() };
    // SAFETY: it is a list of files, and stays while `got` does.
    unsafe {
        let drop = HDROP(got.0.u.hGlobal.0 as isize);
        (0..DragQueryFileW(drop, u32::MAX, None)).map(|n| {
            let mut name = vec![0; DragQueryFileW(drop, n, None) as usize + 1];
            let size = DragQueryFileW(drop, n, Some(&mut name)) as usize;
            OsString::from_wide(&name[..size]).into()
        }).collect()
    }
}

/// Files that are nowhere on a disk (attachments of a mail, files in an archive, pictures of a page): write them into a new folder.
fn made(data: &IDataObject) -> Vec<PathBuf> {
    let Ok(got) = Got::from(data, &form(kind(CFSTR_FILEDESCRIPTORW), TYMED_HGLOBAL, -1)) else { return Vec::new() };
    let Ok(to) = place().and_then(|p| fs::create_dir(&p).map(|()| p)) else { return Vec::new() };
    let all = got.bytes();
    // First how many they are, then one after the other.
    let count = all.first_chunk().map_or(0, |n| u32::from_le_bytes(*n) as usize);
    let entries = all.get(4..).unwrap_or_default().chunks_exact(size_of::<FILEDESCRIPTORW>()).take(count);
    for (n, bytes) in entries.enumerate() {
        // SAFETY: it has the size, and is made of numbers.
        let d = unsafe { bytes.as_ptr().cast::<FILEDESCRIPTORW>().read_unaligned() };
        let name = d.cFileName;
        let Some(file) = below(&String::from_utf16_lossy(&name[..name.iter().position(|c| *c == 0).unwrap_or(name.len())])) else { continue };
        let file = to.join(file);
        let says = |flag: FD_FLAGS| d.dwFlags & flag.0 as u32 != 0;
        if says(FD_ATTRIBUTES) && d.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
            let _ = fs::create_dir_all(file);
            continue;
        }
        let size = says(FD_FILESIZE).then_some((d.nFileSizeHigh as usize) << 32 | d.nFileSizeLow as usize);
        let time = says(FD_WRITESTIME).then_some(d.ftLastWriteTime);
        let _ = write(data, n as i32, file, size, time);
    }
    fs::read_dir(to).into_iter().flatten().flatten().map(|e| e.path()).collect()
}

fn write(data: &IDataObject, n: i32, mut file: PathBuf, size: Option<usize>, time: Option<FILETIME>) -> io::Result<()> {
    let folder = file.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(folder)?;
    if file.exists() {
        let mut taken = fs::read_dir(folder)?.flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect();
        file = folder.join(untaken(&file.file_name().unwrap_or_default().to_string_lossy(), &mut taken));
    }
    let got = Got::from(data, &form(kind(CFSTR_FILECONTENTS), TYMED(TYMED_ISTREAM.0 | TYMED_HGLOBAL.0 | TYMED_ISTORAGE.0), n))?;
    let whole = fill(&got, &file, size, time);
    if whole.is_err() {
        let _ = fs::remove_file(&file);
    }
    whole
}

fn fill(got: &Got, file: &Path, size: Option<usize>, time: Option<FILETIME>) -> io::Result<()> {
    if got.0.tymed == TYMED_ISTORAGE.0 as u32 {
        // A whole mail of Outlook.
        // SAFETY: the medium is of this kind; the path ends with 0.
        unsafe {
            let from = got.0.u.pstg.as_ref().ok_or(io::ErrorKind::InvalidData)?;
            let to = StgCreateDocfile(&HSTRING::from(file.as_os_str()), STGM_CREATE | STGM_READWRITE | STGM_SHARE_EXCLUSIVE, 0)?;
            from.CopyTo(None, None, &to)?;
            return Ok(to.Commit(STGC_DEFAULT.0 as u32)?);
        }
    }
    let mut to = File::create_new(file)?;
    if got.0.tymed == TYMED_ISTREAM.0 as u32 {
        // SAFETY: the medium is of this kind, and it writes at most the size of the buffer.
        unsafe {
            let from = got.0.u.pstm.as_ref().ok_or(io::ErrorKind::InvalidData)?;
            let mut buffer = vec![0u8; 256 * 1024];
            loop {
                let mut n = 0;
                from.Read(buffer.as_mut_ptr().cast(), buffer.len() as u32, Some(&mut n)).ok()?;
                if n == 0 {
                    break;
                }
                to.write_all(&buffer[..n as usize])?;
            }
        }
    } else {
        let all = got.bytes();
        // The memory can be larger than the file.
        to.write_all(&all[..size.unwrap_or(all.len()).min(all.len())])?;
    }
    if let Some(t) = time {
        // In steps of 100 ns since 1601, which is so many seconds before 1970.
        let t = u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        let t = Duration::new(t / 10_000_000, (t % 10_000_000) as u32 * 100);
        if let Some(t) = t.checked_sub(Duration::from_secs(11_644_473_600)) {
            let _ = to.set_modified(SystemTime::UNIX_EPOCH + t);
        }
    }
    Ok(())
}

// ---- into the window -----------------------------------------------------------------------------------------

/// winit does not say where files are before they are let go, and knows only files that are on a disk.
#[implement(IDropTarget)]
struct Target {
    window: HWND,
    scale: Box<dyn Fn() -> f32>,
    over: Box<dyn Fn(Option<(f32, f32)>) -> bool>,
    drop: Box<dyn Fn(&[PathBuf], (f32, f32), bool)>,
    /// It draws the picture that the other program has for its files.
    helper: Option<IDropTargetHelper>,
    /// There is something that we can take.
    files: Cell<bool>,
}

/// Take files for this window, instead of winit.
pub fn listen(window: isize) {
    thread_local! { static NOW: Cell<isize> = const { Cell::new(0) }; }
    if NOW.replace(window) == window {
        return;
    }
    let target: IDropTarget = Target {
        window: HWND(window),
        scale: Box::new(|| crate::screen::window().ui.window().scale_factor()),
        over: Box::new(|at| user::over(None, at)),
        drop: Box::new(user::drop_files),
        // SAFETY: winit has started OLE in this thread.
        helper: unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok(),
        files: Cell::new(false),
    }.into();
    // SAFETY: the window is of this thread. It keeps the target.
    unsafe {
        let _ = RevokeDragDrop(HWND(window));
        let _ = RegisterDragDrop(HWND(window), &target);
    }
}

impl Target {
    fn at(&self, p: &POINTL) -> (f32, f32) {
        let mut p = POINT { x: p.x, y: p.y };
        // SAFETY: it writes only `p`.
        unsafe { ScreenToClient(self.window, &mut p) };
        let scale = (self.scale)();
        (p.x as f32 / scale, p.y as f32 / scale)
    }

    /// What happens to the files if they are let go here.
    fn effect(&self, keys: MODIFIERKEYS_FLAGS, allowed: DROPEFFECT, at: (f32, f32)) -> DROPEFFECT {
        if !self.files.get() || !(self.over)(Some(at)) {
            return DROPEFFECT_NONE;
        }
        let first = if keys.contains(MK_SHIFT) { DROPEFFECT_MOVE } else { DROPEFFECT_COPY };
        [first, DROPEFFECT_COPY, DROPEFFECT_MOVE, DROPEFFECT_LINK].into_iter().find(|e| allowed.contains(*e)).unwrap_or(DROPEFFECT_NONE)
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for Target {
    fn DragEnter(&self, data: Option<&IDataObject>, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let data = data.ok_or(E_POINTER)?;
        self.files.set(OURS.get() || has(data, &form(CF_HDROP.0, TYMED_HGLOBAL, -1)) || has(data, &form(kind(CFSTR_FILEDESCRIPTORW), TYMED_HGLOBAL, -1)));
        // SAFETY: OLE passes a place for the answer.
        unsafe {
            *effect = self.effect(keys, *effect, self.at(at));
            if let Some(h) = &self.helper {
                let _ = h.DragEnter(self.window, data, &POINT { x: at.x, y: at.y }, *effect);
            }
        }
        Ok(())
    }

    fn DragOver(&self, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        // SAFETY: as above.
        unsafe {
            *effect = self.effect(keys, *effect, self.at(at));
            if let Some(h) = &self.helper {
                let _ = h.DragOver(&POINT { x: at.x, y: at.y }, *effect);
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        (self.over)(None);
        if let Some(h) = &self.helper {
            // SAFETY: it needs nothing.
            let _ = unsafe { h.DragLeave() };
        }
        Ok(())
    }

    fn Drop(&self, data: Option<&IDataObject>, keys: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let data = data.ok_or(E_POINTER)?;
        let place = self.at(at);
        // SAFETY: as above.
        let e = unsafe {
            let e = self.effect(keys, *effect, place);
            if let Some(h) = &self.helper {
                let _ = h.Drop(data, &POINT { x: at.x, y: at.y }, e);
            }
            // We move the files ourselves, and later: the other program must not delete them now.
            *effect = if e == DROPEFFECT_MOVE { DROPEFFECT_NONE } else { e };
            e
        };
        let (mut files, mut shift) = (Vec::new(), e == DROPEFFECT_MOVE);
        if e != DROPEFFECT_NONE && !OURS.get() {
            files = listed(data);
            let kept = if files.is_empty() { Some(made(data)) } else if shift { None } else { keep(&files) };
            if let Some(kept) = kept {
                // Moved, so that nothing stays in the folder for a while.
                (files, shift) = (kept, true);
            }
        }
        if e == DROPEFFECT_NONE || files.is_empty() && !OURS.get() {
            (self.over)(None);
            // SAFETY: as above.
            unsafe { *effect = DROPEFFECT_NONE };
        } else {
            (self.drop)(&files, place, shift);
        }
        Ok(())
    }
}

// ---- out of the window ------------------------------------------------------------------------------------------

type Done = Box<dyn FnOnce(std::result::Result<(), String>)>;

/// One file or folder that is given.
struct Good {
    name: String,
    folder: bool,
    /// None: it is on a server.
    path: Option<PathBuf>,
    /// Copy it into a folder under a name.
    bring: Box<dyn Fn(&Path, &str, Done)>,
}

/// What becomes of the files of one drag. Files of a server are brought when they have been let go and the other program asks
/// for them: many ask while the pointer only passes over them.
struct Parcel {
    all: Vec<Good>,
    /// Where each one is, or will be.
    paths: Vec<PathBuf>,
    /// The folder for those of a server.
    to: PathBuf,
    far: bool,
    let_go: Cell<bool>,
    /// How many are still to come. None: nobody has asked.
    left: Cell<Option<usize>>,
    lost: RefCell<HashSet<PathBuf>>,
    /// The other program takes them in the background, and says when it has them.
    in_background: Cell<bool>,
}

impl Parcel {
    fn of(all: Vec<Good>) -> io::Result<Rc<Parcel>> {
        let far = all.iter().any(|g| g.path.is_none());
        let to = if far { place()? } else { PathBuf::new() };
        let mut names = HashSet::new();
        let paths = all.iter().map(|g| g.path.clone().unwrap_or_else(|| to.join(untaken(&mend(&g.name), &mut names)))).collect();
        Ok(Rc::new(Parcel { all, paths, to, far, let_go: Cell::new(false), left: Cell::new(None), lost: RefCell::default(), in_background: Cell::new(false)}))
    }

    fn files(self: &Rc<Self>) -> Result<Vec<PathBuf>> {
        if !self.far || !self.let_go.get() {
            return Ok(self.paths.clone());
        }
        if self.left.get().is_none() {
            fs::create_dir(&self.to).map_err(|_| fault(E_FAIL))?;
            self.left.set(Some(self.all.iter().filter(|g| g.path.is_none()).count()));
            for (g, path) in self.all.iter().zip(&self.paths).filter(|(g, _)| g.path.is_none()) {
                let (me, at) = (self.clone(), path.clone());
                (g.bring)(&self.to, &path.file_name().unwrap_or_default().to_string_lossy(), Box::new(move |end| {
                    if end.is_err() {
                        me.lost.borrow_mut().insert(at);
                    }
                    me.left.set(me.left.get().map(|n| n - 1));
                }));
            }
        }
        wait(|| self.left.get() == Some(0))?;
        let here: Vec<_> = self.paths.iter().filter(|p| !self.lost.borrow().contains(*p)).cloned().collect();
        if here.is_empty() { Err(fault(E_ABORT)) } else { Ok(here) }
    }

    fn clear(&self) {
        if self.far {
            let _ = fs::remove_dir_all(&self.to);
        }
    }
}

#[implement(IDataObject, IDataObjectAsyncCapability)]
struct Goods {
    parcel: Rc<Parcel>,
    /// It has the other forms of files of this computer, and what others put in, such as the picture.
    shell: IDataObject,
    offered: Cell<bool>,
}

/// What the shell itself gives for these files.
fn shell(paths: &[PathBuf]) -> Result<IDataObject> {
    // SAFETY: the paths end with 0; each list is freed once.
    unsafe {
        let ids: Vec<*const ITEMIDLIST> = paths.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p.as_os_str())).cast_const()).collect();
        let array = if ids.iter().any(|i| i.is_null()) { Err(fault(E_INVALIDARG)) } else { SHCreateShellItemArrayFromIDLists(&ids) };
        ids.iter().for_each(|i| ILFree(Some(*i)));
        array?.BindToHandler(None, &BHID_DataObject)
    }
}

impl Goods {
    fn of(parcel: Rc<Parcel>) -> Result<IDataObject> {
        let local = if parcel.far { None } else { shell(&parcel.paths).ok() };
        // SAFETY: an empty one.
        let shell = local.map_or_else(|| unsafe { SHCreateDataObject(None, None, None) }, Ok)?;
        Ok(Goods { parcel, shell, offered: Cell::new(true) }.into())
    }

    /// The forms that are ours.
    fn forms() -> [FORMATETC; 2] {
        [form(CF_HDROP.0, TYMED_HGLOBAL, -1), form(kind(CFSTR_PREFERREDDROPEFFECT), TYMED_HGLOBAL, -1)]
    }

    /// Which one of them is asked for.
    fn own(asked: *const FORMATETC) -> Option<usize> {
        // SAFETY: the caller passes a form, or null.
        let a = unsafe { asked.as_ref() }?;
        Self::forms().iter().position(|f| f.cfFormat == a.cfFormat && f.dwAspect == a.dwAspect && f.tymed & a.tymed != 0)
    }
}

#[allow(non_snake_case)]
impl IDataObject_Impl for Goods {
    fn GetData(&self, asked: *const FORMATETC) -> Result<STGMEDIUM> {
        match Self::own(asked) {
            Some(0) => medium(&list(&self.parcel.files()?)),
            // What was brought is moved from its folder, not copied again. Before, the pointer is to say what happens to the files.
            Some(_) => medium(&(if self.parcel.far && self.parcel.let_go.get() { DROPEFFECT_MOVE } else { DROPEFFECT_COPY }).0.to_le_bytes()),
            // SAFETY: what came in goes on, here and below.
            None => unsafe { self.shell.GetData(asked) },
        }
    }
    fn GetDataHere(&self, asked: *const FORMATETC, medium: *mut STGMEDIUM) -> Result<()> {
        unsafe { self.shell.GetDataHere(asked, medium) }
    }
    fn QueryGetData(&self, asked: *const FORMATETC) -> HRESULT {
        if Self::own(asked).is_some() { S_OK } else { unsafe { self.shell.QueryGetData(asked) } }
    }
    fn GetCanonicalFormatEtc(&self, _asked: *const FORMATETC, out: *mut FORMATETC) -> HRESULT {
        // SAFETY: the caller passes a place for the answer, or null.
        if let Some(out) = unsafe { out.as_mut() } {
            out.ptd = std::ptr::null_mut();
        }
        DATA_S_SAMEFORMATETC
    }
    fn SetData(&self, form: *const FORMATETC, medium: *const STGMEDIUM, give: BOOL) -> Result<()> {
        if unsafe { form.as_ref() }.is_some_and(|f| f.cfFormat == kind(CFSTR_PERFORMEDDROPEFFECT)) {
            self.parcel.clear();
        }
        unsafe { self.shell.SetData(form, medium, give) }
    }
    fn EnumFormatEtc(&self, direction: u32) -> Result<IEnumFORMATETC> {
        if direction != DATADIR_GET.0 as u32 {
            return Err(fault(E_NOTIMPL));
        }
        let mut all = Self::forms().to_vec();
        // SAFETY: it writes at most one form.
        unsafe {
            let more = self.shell.EnumFormatEtc(direction)?;
            let (mut one, mut n) = ([FORMATETC::default()], 0);
            while more.Next(&mut one, Some(&mut n)).is_ok() && n == 1 {
                if Self::own(&one[0]).is_none() {
                    all.push(one[0]);
                }
            }
            SHCreateStdEnumFmtEtc(&all)
        }
    }
    fn DAdvise(&self, _form: *const FORMATETC, _flags: u32, _sink: Option<&IAdviseSink>) -> Result<u32> {
        Err(fault(OLE_E_ADVISENOTSUPPORTED))
    }
    fn DUnadvise(&self, _connection: u32) -> Result<()> {
        Err(fault(OLE_E_ADVISENOTSUPPORTED))
    }
    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(fault(OLE_E_ADVISENOTSUPPORTED))
    }
}

/// With it the Explorer goes on while the files come.
#[allow(non_snake_case)]
impl IDataObjectAsyncCapability_Impl for Goods {
    fn SetAsyncMode(&self, on: BOOL) -> Result<()> {
        self.offered.set(on.as_bool());
        Ok(())
    }
    fn GetAsyncMode(&self) -> Result<BOOL> {
        Ok(self.offered.get().into())
    }
    fn StartOperation(&self, _reserved: Option<&IBindCtx>) -> Result<()> {
        self.parcel.in_background.set(true);
        Ok(())
    }
    fn InOperation(&self) -> Result<BOOL> {
        Ok(self.parcel.in_background.get().into())
    }
    fn EndOperation(&self, _result: HRESULT, _reserved: Option<&IBindCtx>, _effects: u32) -> Result<()> {
        self.parcel.in_background.set(false);
        self.parcel.clear();
        Ok(())
    }
}

#[implement(IDropSource)]
struct Source(Rc<Parcel>);

#[allow(non_snake_case)]
impl IDropSource_Impl for Source {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            return DRAGDROP_S_CANCEL;
        }
        let held = keys.contains(MK_LBUTTON);
        self.0.let_go.set(!held);
        if held { S_OK } else { DRAGDROP_S_DROP }
    }
    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// The icons of the first files, one behind the other.
fn picture(all: &[Good]) -> Option<SHDRAGIMAGE> {
    const STEP: i32 = 8;
    // SAFETY: each thing that is made here is freed here, but the bitmap; the pixels have the size that is asked for.
    unsafe {
        let icons: IImageList = SHGetImageList(SHIL_EXTRALARGE as i32).ok()?;
        let (mut side, mut same) = (0, 0);
        icons.GetIconSize(&mut side, &mut same).ok()?;
        let few = &all[..all.len().min(3)];
        let size = side + STEP * (few.len() as i32 - 1);
        let head = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
        let mut pixels = std::ptr::null_mut();
        let dc = CreateCompatibleDC(None);
        let bitmap = CreateDIBSection(dc, &BITMAPINFO { bmiHeader: head, ..Default::default() }, DIB_RGB_COLORS, &mut pixels, None, 0).ok()?;
        let before = SelectObject(dc, bitmap);
        for (n, g) in few.iter().enumerate().rev() {
            // What is not on this computer has the icon of its kind.
            let (name, more) = g.path.as_ref().map_or((OsStr::new(&g.name), SHGFI_USEFILEATTRIBUTES), |p| (p.as_os_str(), SHGFI_FLAGS(0)));
            let like: FILE_FLAGS_AND_ATTRIBUTES = if g.folder { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL };
            let mut i = SHFILEINFOW::default();
            SHGetFileInfoW(&HSTRING::from(name), like, Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | more);
            if let Ok(icon) = icons.GetIcon(i.iIcon, ILD_TRANSPARENT.0) {
                let _ = DrawIconEx(dc, STEP * n as i32, STEP * n as i32, icon, side, side, 0, None, DI_NORMAL);
                let _ = DestroyIcon(icon);
            }
        }
        let _ = GdiFlush();
        // Windows wants the colours as they are without the transparency.
        for p in std::slice::from_raw_parts_mut(pixels.cast::<[u8; 4]>(), (size * size) as usize) {
            let a = u32::from(p[3]).max(1);
            (0..3).for_each(|c| p[c] = (u32::from(p[c]) * 255 / a).min(255) as u8);
        }
        SelectObject(dc, before);
        DeleteDC(dc);
        Some(SHDRAGIMAGE { sizeDragImage: SIZE { cx: size, cy: size }, ptOffset: POINT { x: size / 2, y: size * 9 / 10 }, hbmpDragImage: bitmap, crColorKey: COLORREF(u32::MAX) })
    }
}

fn dress(data: &IDataObject, all: &[Good]) -> Result<()> {
    let Some(p) = picture(all) else { return Ok(()) };
    // SAFETY: the bitmap belongs to the helper when it has taken it.
    unsafe {
        let r = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).and_then(|h: IDragSourceHelper| h.InitializeFromBitmap(&p, data));
        if r.is_err() {
            DeleteObject(p.hbmpDragImage);
        }
        r
    }
}

type Job = Box<dyn FnOnce()>;
thread_local! { static NEXT: Cell<Option<Job>> = const { Cell::new(None) }; }

/// Give files to another program: it takes them where the button is let go.
pub fn drag(_window: &impl HasWindowHandle, all: Vec<Gift>, ended: Job) -> std::result::Result<(), String> {
    let goods = all.into_iter().map(|g| Good { name: g.name.clone(), folder: g.folder, path: g.path.clone(), bring: Box::new(move |to, name, done| g.bring(to, name, done)) }).collect();
    let parcel = Parcel::of(goods).map_err(|e| e.to_string())?;
    let data = Goods::of(parcel.clone()).map_err(|e| e.message().to_string())?;
    // Without a picture the pointer is there.
    let _ = dress(&data, &parcel.all);
    NEXT.set(Some(Box::new(move || {
        run(&data, &parcel);
        ended();
        // Slint has not heard that the button was let go.
        let w = crate::screen::window();
        w.ui.window().dispatch_event(WindowEvent::PointerReleased { position: LogicalPosition::new(-9999.0, -9999.0), button: PointerEventButton::Left });
        w.ui.window().dispatch_event(WindowEvent::PointerExited);
    })));
    // This is called from within winit, which keeps back all events until it has returned: the window would stand still. A timer
    // of Windows runs outside.
    // SAFETY: the function is there as long as the program.
    match unsafe { SetTimer(None, 0, 10, Some(begin)) } {
        0 => {
            NEXT.set(None);
            Err(io::Error::last_os_error().to_string())
        }
        _ => Ok(()),
    }
}

unsafe extern "system" fn begin(_window: HWND, _message: u32, timer: usize, _time: u32) {
    // SAFETY: the timer is ours.
    let _ = unsafe { KillTimer(None, timer) };
    if let Some(f) = NEXT.take() {
        f();
    }
}

fn run(data: &IDataObject, parcel: &Rc<Parcel>) {
    let source: IDropSource = Source(parcel.clone()).into();
    let more = if parcel.far { DROPEFFECT_NONE } else { DROPEFFECT_LINK };
    OURS.set(true);
    let r = let_go_of(data, &source, DROPEFFECT_COPY | DROPEFFECT_MOVE | more);
    OURS.set(false);
    // The other program says when it is done. If it does not, the files stay until a later start: it can still need them.
    if r != DRAGDROP_S_DROP {
        parcel.clear();
    }
}

fn let_go_of(data: &IDataObject, source: &IDropSource, allowed: DROPEFFECT) -> HRESULT {
    let _going = Going::on();
    let mut effect = DROPEFFECT_NONE;
    // SAFETY: both live until it returns.
    unsafe {
        // Windows begins with the first message of the mouse. Until then everything would stand still, also when the button is
        // up already.
        let held = if GetKeyState(i32::from(VK_LBUTTON.0)) < 0 { MK_LBUTTON.0 } else { 0 };
        let _ = PostThreadMessageW(GetCurrentThreadId(), WM_MOUSEMOVE, WPARAM(held as usize), LPARAM(0));
        DoDragDrop(data, source, allowed, &mut effect)
    }
}

// ---- while Windows has the loop -----------------------------------------------------------------------------------

/// Slint's timers run in winit's loop. While another loop of this thread runs, a timer of Windows calls them: shortly after each
/// message, as that can have set one, and when the next one is due.
struct Going(HHOOK);

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    static TICK: Cell<Option<(usize, Instant)>> = const { Cell::new(None) };
    /// Messages since the last tick.
    static SEEN: Cell<u32> = const { Cell::new(0) };
    /// The program is to end.
    static ENDED: Cell<bool> = const { Cell::new(false) };
    static WAITING: Cell<u32> = const { Cell::new(0) };
}

impl Going {
    fn on() -> Option<Going> {
        // SAFETY: the function is there as long as the program, and is called only in this thread.
        let hook = unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(message), None, GetCurrentThreadId()) }.ok()?;
        DEPTH.set(DEPTH.get() + 1);
        tick_in(SOON);
        Some(Going(hook))
    }
}

impl Drop for Going {
    fn drop(&mut self) {
        DEPTH.set(DEPTH.get() - 1);
        // SAFETY: it was set by `on`.
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

const SOON: Duration = Duration::from_millis(10);

fn tick_in(d: Duration) {
    let due = Instant::now() + d;
    let now = TICK.get();
    if now.is_none_or(|(_, before)| due < before) {
        // SAFETY: the function is there as long as the program. The number of a timer that runs sets that one again.
        let id = unsafe { SetTimer(None, now.map_or(0, |n| n.0), d.as_millis().min(i32::MAX as u128) as u32, Some(tick)) };
        TICK.set((id != 0).then_some((id, due)));
    }
}

unsafe extern "system" fn tick(_window: HWND, _message: u32, timer: usize, _time: u32) {
    // SAFETY: the timer is ours.
    let _ = unsafe { KillTimer(None, timer) };
    TICK.set(None);
    update_timers_and_animations();
    if DEPTH.get() == 0 {
        return;
    }
    if let Some(d) = duration_until_next_timer_update() {
        tick_in(d.max(SOON));
    }
    // The answer comes with a message too, and that alone is no reason to ask again.
    if SEEN.replace(0) > 1 && WAITING.get() > 0 {
        let _ = slint::winit_030::invoke_from_active_event_loop(|l| {
            if l.exiting() {
                ENDED.set(true);
            }
        });
    }
}

unsafe extern "system" fn message(code: i32, how: WPARAM, what: LPARAM) -> LRESULT {
    if code >= 0 && how.0 as u32 == PM_REMOVE.0 {
        // SAFETY: Windows passes a message with this code.
        let m = unsafe { &*(what.0 as *const MSG) };
        if m.message != WM_TIMER || m.hwnd.0 != 0 {
            SEEN.set(SEEN.get().saturating_add(1));
            tick_in(SOON);
        }
    }
    // SAFETY: what came in goes on.
    unsafe { CallNextHookEx(None, code, how, what) }
}

/// Go on with everything until this is so, or the program ends.
fn wait(ready: impl Fn() -> bool) -> Result<()> {
    struct Waiting;
    impl Drop for Waiting {
        fn drop(&mut self) {
            WAITING.set(WAITING.get() - 1);
        }
    }
    let _going = Going::on();
    WAITING.set(WAITING.get() + 1);
    let _waiting = Waiting;
    while !ready() {
        let mut m = MSG::default();
        // SAFETY: it writes only `m`, which then goes to its window.
        unsafe {
            match GetMessageW(&mut m, None, 0, 0).0 {
                // For the loops around this one.
                0 => PostQuitMessage(m.wParam.0 as i32),
                -1 => return Err(windows::core::Error::from_win32()),
                _ => {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
        if m.message == WM_QUIT || ENDED.get() {
            return Err(fault(E_ABORT));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::ComInterface;
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Threading::GetCurrentProcessId;

    fn ole() {
        // SAFETY: it needs nothing.
        unsafe { OleInitialize(None) }.unwrap();
    }

    /// A folder of its own for a test. It is not in a folder that is removed for its files being only for a while.
    fn scratch(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("drag-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    type Heard = Rc<RefCell<Vec<(Vec<PathBuf>, (f32, f32), bool)>>>;

    /// A target that takes files right of 100, and what it has got.
    fn target() -> (IDropTarget, Heard, Rc<Cell<bool>>) {
        let (heard, marked) = (Heard::default(), Rc::new(Cell::new(false)));
        let (h, m) = (heard.clone(), marked.clone());
        let t = Target {
            window: HWND(0),
            scale: Box::new(|| 2.0),
            over: Box::new(move |at| {
                m.set(at.is_some_and(|a| a.0 > 100.0));
                m.get()
            }),
            drop: Box::new(move |all, at, shift| h.borrow_mut().push((all.to_vec(), at, shift))),
            helper: None,
            files: Cell::new(false),
        };
        (t.into(), heard, marked)
    }

    fn enter(t: &IDropTarget, data: &IDataObject, keys: MODIFIERKEYS_FLAGS, x: i32, allowed: DROPEFFECT) -> DROPEFFECT {
        let mut e = allowed;
        unsafe { t.DragEnter(data, keys, POINTL { x, y: 40 }, &mut e) }.unwrap();
        e
    }

    fn let_go(t: &IDropTarget, data: &IDataObject, keys: MODIFIERKEYS_FLAGS, x: i32, allowed: DROPEFFECT) -> DROPEFFECT {
        enter(t, data, keys, x, allowed);
        let mut e = allowed;
        unsafe { t.Drop(data, keys, POINTL { x, y: 40 }, &mut e) }.unwrap();
        e
    }

    const NO_KEY: MODIFIERKEYS_FLAGS = MODIFIERKEYS_FLAGS(0);
    const ANY: DROPEFFECT = DROPEFFECT(7);

    #[test]
    fn files_of_another_program() {
        ole();
        // The target folder of the build is not one for files that go away.
        let own = std::env::current_exe().unwrap();
        let data = shell(&[own.clone()]).unwrap();
        let (t, heard, marked) = target();
        assert_eq!(enter(&t, &data, MK_LBUTTON, 100, ANY), DROPEFFECT_NONE);
        assert_eq!(enter(&t, &data, MK_LBUTTON, 300, ANY), DROPEFFECT_COPY);
        assert_eq!(enter(&t, &data, MK_LBUTTON | MK_SHIFT, 300, ANY), DROPEFFECT_MOVE);
        assert_eq!(enter(&t, &data, MK_LBUTTON | MK_SHIFT, 300, DROPEFFECT_COPY), DROPEFFECT_COPY);
        let mut e = ANY;
        unsafe { t.DragOver(MK_LBUTTON, POINTL { x: 100, y: 40 }, &mut e) }.unwrap();
        assert!(e == DROPEFFECT_NONE && !marked.get());
        enter(&t, &data, MK_LBUTTON, 300, ANY);
        assert!(marked.get());
        unsafe { t.DragLeave() }.unwrap();
        assert!(!marked.get() && heard.borrow().is_empty());

        assert_eq!(let_go(&t, &data, NO_KEY, 300, ANY), DROPEFFECT_COPY);
        assert_eq!(let_go(&t, &data, MK_SHIFT, 300, ANY), DROPEFFECT_NONE, "we move them, not the other program");
        assert_eq!(let_go(&t, &data, NO_KEY, 100, ANY), DROPEFFECT_NONE);
        let far = keep(&[own.clone()]).is_none();
        assert!(far || std::env::current_exe().unwrap().starts_with(std::env::temp_dir()));
        if far {
            assert_eq!(*heard.borrow(), [(vec![own.clone()], (150.0, 20.0), false), (vec![own], (150.0, 20.0), true)]);
        }

        // Ours come back: shellship-ui knows them.
        heard.borrow_mut().clear();
        OURS.set(true);
        let nothing: IDataObject = unsafe { SHCreateDataObject(None, None, None) }.unwrap();
        assert_eq!(let_go(&t, &nothing, NO_KEY, 300, ANY), DROPEFFECT_COPY);
        OURS.set(false);
        assert_eq!(*heard.borrow(), [(vec![], (150.0, 20.0), false)]);
        assert_eq!(let_go(&t, &nothing, NO_KEY, 300, ANY), DROPEFFECT_NONE);
        assert!(heard.borrow().len() == 1 && !marked.get());
    }

    #[test]
    fn files_that_their_program_deletes_after_the_drag() {
        ole();
        let from = scratch("unpacked");
        fs::create_dir_all(from.join("a/b")).unwrap();
        fs::write(from.join("a/b/c.txt"), "c").unwrap();
        let (t, heard, _) = target();
        let_go(&t, &shell(&[from.join("a")]).unwrap(), NO_KEY, 300, DROPEFFECT_COPY);
        fs::remove_dir_all(&from).unwrap();
        let (files, _, shift) = heard.borrow_mut().pop().unwrap();
        assert!(files.len() == 1 && files[0].ends_with("a") && shift);
        assert_eq!(fs::read(files[0].join("b/c.txt")).unwrap(), b"c");
        fs::remove_dir_all(files[0].parent().unwrap()).unwrap();
    }

    #[test]
    fn names_that_others_choose() {
        for bad in ["", "..", r"..\x", r"a\..\..\x", r"\x", r"\\server\share\x", "/etc/x", r"a\\b", "./x", r".\x"] {
            assert_eq!(below(bad), None, "{bad}");
        }
        for (name, is) in [
            (r"C:\Windows\x.dll", r"C_\Windows\x.dll"), ("C:x", "C_x"), ("a.txt:stream", "a.txt_stream"), (r"\\?\C:\x".trim_start_matches('\\'), r"_\C_\x"), ("nul", "_nul"),
            (r"a\COM1.txt", r"a\_COM1.txt"), ("COM10", "COM10"), ("aux .x", "_aux .x"), ("...", "_"), (r"... \x", r"_\x"), (".. ", "_"), ("x. ", "x"), ("a\u{1}\nb", "a__b"), (r"a\b\", r"a\b"), ("ä/b c.txt", r"ä\b c.txt"),
        ] {
            assert_eq!(below(name).as_deref(), Some(Path::new(is)), "{name}");
            assert!(Path::new(is).components().all(|c| matches!(c, std::path::Component::Normal(_))), "{is}");
        }
        let mut taken = HashSet::new();
        assert_eq!(["A.txt", "a.TXT", "a.txt", ".x", ".x"].map(|n| untaken(n, &mut taken)), ["A.txt", "a (2).TXT", "a (3).txt", ".x", ".x (2)"]);
    }

    /// What a mail program or an archive gives: names and contents, but no files.
    #[implement(IDataObject)]
    struct Contents(Vec<(&'static str, Option<&'static [u8]>)>);

    #[allow(non_snake_case)]
    impl IDataObject_Impl for Contents {
        fn GetData(&self, f: *const FORMATETC) -> Result<STGMEDIUM> {
            let f = unsafe { &*f };
            if f.cfFormat == kind(CFSTR_FILEDESCRIPTORW) {
                let mut all = (self.0.len() as u32).to_le_bytes().to_vec();
                for (name, what) in &self.0 {
                    let mut d = FILEDESCRIPTORW { dwFlags: (FD_ATTRIBUTES.0 | FD_WRITESTIME.0) as u32, dwFileAttributes: if what.is_none() { FILE_ATTRIBUTE_DIRECTORY.0 } else { 0 }, ..Default::default() };
                    // 2020-01-01
                    let t = (1_577_836_800 + 11_644_473_600u64) * 10_000_000;
                    d.ftLastWriteTime = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
                    let mut wide = [0; 260];
                    name.encode_utf16().enumerate().for_each(|(n, c)| wide[n] = c);
                    d.cFileName = wide;
                    all.extend(unsafe { std::slice::from_raw_parts((&raw const d).cast::<u8>(), size_of::<FILEDESCRIPTORW>()) });
                }
                return medium(&all);
            }
            let what = self.0.get(f.lindex as usize).and_then(|c| c.1).filter(|_| f.cfFormat == kind(CFSTR_FILECONTENTS)).ok_or(DV_E_FORMATETC)?;
            if f.lindex % 2 == 0 {
                return medium(what);
            }
            let s = unsafe { SHCreateMemStream(Some(what)) };
            Ok(STGMEDIUM { tymed: TYMED_ISTREAM.0 as u32, u: STGMEDIUM_0 { pstm: std::mem::ManuallyDrop::new(s) }, pUnkForRelease: std::mem::ManuallyDrop::new(None) })
        }
        fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> {
            Err(fault(E_NOTIMPL))
        }
        fn QueryGetData(&self, f: *const FORMATETC) -> HRESULT {
            if [kind(CFSTR_FILEDESCRIPTORW), kind(CFSTR_FILECONTENTS)].contains(&unsafe { &*f }.cfFormat) { S_OK } else { DV_E_FORMATETC }
        }
        fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, _: *mut FORMATETC) -> HRESULT {
            E_NOTIMPL
        }
        fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> Result<()> {
            Err(fault(E_NOTIMPL))
        }
        fn EnumFormatEtc(&self, _: u32) -> Result<IEnumFORMATETC> {
            Err(fault(E_NOTIMPL))
        }
        fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Option<&IAdviseSink>) -> Result<u32> {
            Err(fault(E_NOTIMPL))
        }
        fn DUnadvise(&self, _: u32) -> Result<()> {
            Err(fault(E_NOTIMPL))
        }
        fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
            Err(fault(E_NOTIMPL))
        }
    }

    /// All files below a folder, with what is in them.
    fn tree(p: &Path) -> Vec<(String, Vec<u8>)> {
        let mut all: Vec<_> = fs::read_dir(p).unwrap().flatten().flat_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() { tree(&e.path()).into_iter().map(|(n, b)| (format!("{name}/{n}"), b)).chain([(format!("{name}/"), vec![])]).collect() } else { vec![(name, fs::read(e.path()).unwrap())] }
        }).collect();
        all.sort();
        all
    }

    #[test]
    fn files_that_are_on_no_disk() {
        ole();
        let data: IDataObject = Contents(vec![("mail.txt", Some(b"one")), (r"in\b.txt", Some(b"two")), (r"..\out.txt", Some(b"bad")), (r"\\server\out.txt", Some(b"bad")), ("empty", None), ("MAIL.txt", Some(b"three")), (r"c:\out.txt", Some(b"four")), (r"in\..\..\out.txt", None)]).into();
        let (t, heard, _) = target();
        assert_eq!(let_go(&t, &data, NO_KEY, 300, DROPEFFECT_COPY | DROPEFFECT_LINK), DROPEFFECT_COPY);
        let (files, _, shift) = heard.borrow_mut().pop().unwrap();
        let to = files[0].parent().unwrap();
        let is = tree(to);
        assert!(shift && files.len() == 5, "{files:?}");
        let should: [(&str, &[u8]); 7] = [("MAIL (2).txt", b"three"), ("c_/", b""), ("c_/out.txt", b"four"), ("empty/", b""), ("in/", b""), ("in/b.txt", b"two"), ("mail.txt", b"one")];
        assert_eq!(is.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect::<Vec<_>>(), should);
        assert_eq!(fs::metadata(to.join("mail.txt")).unwrap().modified().unwrap(), SystemTime::UNIX_EPOCH + Duration::from_secs(1_577_836_800));
        // Nothing came to be beside the folder.
        assert!(!to.parent().unwrap().join("out.txt").exists());
        fs::remove_dir_all(to).unwrap();
    }

    type Asked = Rc<RefCell<Vec<String>>>;

    /// Files of a server: they come later, from a message as the transfers do. "bad" does not come.
    fn far(names: &[&'static str], asked: &Asked) -> Vec<Good> {
        names.iter().map(|name| {
            let asked = asked.clone();
            Good {
                name: (*name).into(),
                folder: false,
                path: None,
                bring: Box::new(move |to, name, done| {
                    asked.borrow_mut().push(name.into());
                    let (to, bad) = (to.join(name), name == "bad");
                    later(Box::new(move || {
                        if !bad {
                            fs::write(to, "far").unwrap();
                        }
                        done(if bad { Err(String::new()) } else { Ok(()) });
                    }));
                }),
            }
        }).collect()
    }

    /// Call it from a message.
    fn later(f: Job) {
        thread_local! { static ALL: RefCell<Vec<Job>> = const { RefCell::new(Vec::new()) }; }
        unsafe extern "system" fn call(_: HWND, _: u32, timer: usize, _: u32) {
            let _ = unsafe { KillTimer(None, timer) };
            let f = ALL.with_borrow_mut(|a| a.remove(0));
            f();
        }
        ALL.with_borrow_mut(|a| a.push(f));
        unsafe { SetTimer(None, 0, 20, Some(call)) };
    }

    fn effect(data: &IDataObject) -> u32 {
        u32::from_le_bytes(Got::from(data, &Goods::forms()[1]).unwrap().bytes()[..4].try_into().unwrap())
    }

    #[test]
    fn files_of_a_server_come_when_they_are_let_go() {
        ole();
        let asked = Asked::default();
        let mut all = far(&["a.txt", "A.txt", "bad", "x:y"], &asked);
        let here = std::env::current_exe().unwrap();
        all.push(Good { name: "here".into(), folder: false, path: Some(here.clone()), bring: Box::new(|_, _, _| panic!("it is here")) });
        let parcel = Parcel::of(all).unwrap();
        let data = Goods::of(parcel.clone()).unwrap();
        dress(&data, &parcel.all).unwrap();

        // The pointer passes over programs.
        let forms = unsafe { data.EnumFormatEtc(DATADIR_GET.0 as u32) }.unwrap();
        let (mut one, mut n, mut kinds) = ([FORMATETC::default()], 0, Vec::new());
        while unsafe { forms.Next(&mut one, Some(&mut n)) }.is_ok() && n == 1 {
            kinds.push(one[0].cfFormat);
            assert!(has(&data, &one[0]), "{}", one[0].cfFormat);
        }
        assert!(kinds.contains(&CF_HDROP.0) && kinds.contains(&kind(CFSTR_PREFERREDDROPEFFECT)), "{kinds:?}");
        let expected = |all: &[&str]| all.iter().map(|n| parcel.to.join(n)).chain([here.clone()]).collect::<Vec<_>>();
        assert_eq!(listed(&data), expected(&["a.txt", "A (2).txt", "bad", "x_y"]));
        assert!(asked.borrow().is_empty() && !parcel.to.exists() && effect(&data) == DROPEFFECT_COPY.0);

        // The button is let go.
        let source: IDropSource = Source(parcel.clone()).into();
        assert_eq!(unsafe { source.QueryContinueDrag(false, MK_LBUTTON) }, S_OK);
        assert_eq!(unsafe { source.QueryContinueDrag(true, MK_LBUTTON) }, DRAGDROP_S_CANCEL);
        assert!(!parcel.let_go.get());
        assert_eq!(unsafe { source.QueryContinueDrag(false, NO_KEY) }, DRAGDROP_S_DROP);
        let background: IDataObjectAsyncCapability = data.cast().unwrap();
        assert!(unsafe { background.GetAsyncMode() }.unwrap().as_bool());
        unsafe { background.StartOperation(None) }.unwrap();
        assert!(unsafe { background.InOperation() }.unwrap().as_bool());
        assert_eq!(listed(&data), expected(&["a.txt", "A (2).txt", "x_y"]));
        assert_eq!(listed(&data).len(), 4);
        assert_eq!(*asked.borrow(), ["a.txt", "A (2).txt", "bad", "x_y"], "each one once");
        assert_eq!((effect(&data), tree(&parcel.to).len()), (DROPEFFECT_MOVE.0, 3));
        unsafe { background.EndOperation(S_OK, None, DROPEFFECT_MOVE.0) }.unwrap();
        assert!(!parcel.to.exists() && here.exists());
    }

    #[test]
    fn nothing_comes_from_the_server() {
        ole();
        let parcel = Parcel::of(far(&["bad"], &Asked::default())).unwrap();
        let data = Goods::of(parcel.clone()).unwrap();
        parcel.let_go.set(true);
        assert!(listed(&data).is_empty());
        parcel.clear();
        assert!(!parcel.to.exists());
    }

    #[test]
    fn files_of_this_computer_as_the_shell_gives_them() {
        ole();
        let all = || vec![Good { name: "x".into(), folder: false, path: Some(std::env::current_exe().unwrap()), bring: Box::new(|_, _, _| panic!("it is here")) }];
        let parcel = Parcel::of(all()).unwrap();
        let data = Goods::of(parcel.clone()).unwrap();
        assert!(has(&data, &form(kind(CFSTR_SHELLIDLIST), TYMED_HGLOBAL, -1)));
        parcel.let_go.set(true);
        assert!(listed(&data) == parcel.paths && effect(&data) == DROPEFFECT_COPY.0);
        parcel.clear();
        assert!(parcel.paths[0].exists());
        let p = picture(&parcel.all).unwrap();
        assert!(p.sizeDragImage.cx >= 32);
        unsafe { DeleteObject(p.hbmpDragImage) };
    }

    /// The folder of the Explorer itself takes them.
    #[test]
    fn the_explorer_takes_files_of_a_server() {
        ole();
        let to = scratch("explorer");
        let asked = Asked::default();
        let parcel = Parcel::of(far(&["a.txt", "b.txt"], &asked)).unwrap();
        let data = Goods::of(parcel.clone()).unwrap();
        let folder: IShellFolder = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(to.as_os_str()), None).unwrap().BindToHandler(None, &BHID_SFObject) }.unwrap();
        let target: IDropTarget = unsafe { folder.CreateViewObject(None) }.unwrap();
        assert_eq!(enter(&target, &data, MK_LBUTTON, 0, DROPEFFECT_COPY | DROPEFFECT_MOVE), DROPEFFECT_COPY);
        assert!(asked.borrow().is_empty());
        parcel.let_go.set(true);
        let mut e = DROPEFFECT_COPY | DROPEFFECT_MOVE;
        unsafe { target.Drop(&data, NO_KEY, POINTL::default(), &mut e) }.unwrap();
        assert!(parcel.in_background.get());
        // It works in a thread of its own, and calls us when it is done. A message comes at least once a second, for the end.
        let started = Instant::now();
        unsafe extern "system" fn nothing(_: HWND, _: u32, _: usize, _: u32) {}
        let timer = unsafe { SetTimer(None, 0, 1000, Some(nothing)) };
        wait(|| !parcel.to.exists() || started.elapsed() > Duration::from_secs(20)).unwrap();
        let _ = unsafe { KillTimer(None, timer) };
        assert!(!parcel.to.exists());
        assert_eq!(tree(&to), [("a.txt".to_string(), b"far".to_vec()), ("b.txt".to_string(), b"far".to_vec())]);
        fs::remove_dir_all(to).unwrap();
    }

    /// A real drag, where nobody sees it: in the session of services, which has no screen.
    #[test]
    fn the_program_goes_on_while_something_is_dragged() {
        let mut session = 1;
        unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) }.unwrap();
        if session != 0 {
            println!("not in session 0");
            return;
        }
        ole();
        #[implement(IDropSource)]
        struct Held(Rc<Cell<u32>>);
        #[allow(non_snake_case)]
        impl IDropSource_Impl for Held {
            fn QueryContinueDrag(&self, escape: BOOL, _: MODIFIERKEYS_FLAGS) -> HRESULT {
                if escape.as_bool() || self.0.get() >= 5 { DRAGDROP_S_CANCEL } else { S_OK }
            }
            fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
                DRAGDROP_S_USEDEFAULTCURSORS
            }
        }
        struct Clock(Instant);
        impl slint::platform::Platform for Clock {
            fn create_window_adapter(&self) -> std::result::Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
                Err(slint::PlatformError::NoPlatform)
            }
            fn duration_since_start(&self) -> Duration {
                self.0.elapsed()
            }
        }
        let _ = slint::platform::set_platform(Box::new(Clock(Instant::now())));
        let calls = Rc::new(Cell::new(0));
        fn again(calls: Rc<Cell<u32>>) {
            slint::Timer::single_shot(Duration::from_millis(30), move || {
                calls.set(calls.get() + 1);
                again(calls);
            });
        }
        again(calls.clone());
        let data: IDataObject = unsafe { SHCreateDataObject(None, None, None) }.unwrap();
        // Nothing moves the pointer.
        let r = let_go_of(&data, &Held(calls.clone()).into(), DROPEFFECT_COPY);
        assert!(r == DRAGDROP_S_CANCEL && calls.get() >= 5);
    }

    #[test]
    fn what_earlier_runs_have_left() {
        let temp = scratch("tidy");
        for n in ["ShellShip-1-0", "ShellShip-2-0", "ShellShip-3", "Other-1"] {
            fs::create_dir_all(temp.join(n).join("0")).unwrap();
        }
        let lock = |n: &str| File::options().write(true).create_new(true).share_mode(0).open(temp.join(n).join(LOCK)).unwrap();
        drop(lock("ShellShip-1-0"));
        let runs = lock("ShellShip-2-0");
        let there = || fs::read_dir(&temp).unwrap().count();
        tidy_in(&temp, Duration::from_secs(3600));
        assert_eq!(there(), 4, "they are new");
        tidy_in(&temp, Duration::ZERO);
        assert!(there() == 3 && !temp.join("ShellShip-1-0").exists());
        drop(runs);
        fs::remove_dir_all(temp).unwrap();
    }
}
