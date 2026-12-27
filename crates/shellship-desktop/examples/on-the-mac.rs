//! ShellShip with real mouse events on a Mac: `on-the-mac FOLDER [x,y | double:x,y | right:x,y | control:x,y | type:TEXT | key:NAME | move:x,y | size:W,H | select:NAME,NAME | wait:MS |
//! go:PANE,PLACE | over:PANE,ROW=WHAT | drop:PANE,ROW=WHAT | shift-drop:... | lift:PANE,NAME | fetch:FOLDER | end | Menu>Entry ...]` presses at each
//! place of the window (from its top left corner), selects files or uses an entry of the menu bar, says what
//! arrived, and puts pictures of the window in the folder. SHELLSHIP_OPEN is the folder that it shows.
//! It needs no permission, because it only touches and photographs its own window.
//!
//! macOS lets no program make up a drag, so the last steps speak for it: `over` and `drop` ask the window as macOS does while files are
//! over it (WHAT: files:PATH;PATH, names:PATH;PATH as old programs give them, ours for what was lifted). `lift` gives files to the system, which takes them here instead of dragging them, `fetch` asks for those of
//! a server as the Finder does, and `end` lets the button go. ROW is the name of a file or a folder, or nothing for the free place below.
#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use std::time::Duration;

    use shellship_desktop::screen::window as shown;
    use shellship_ui::inside::app::app;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Imp, NSObject, ProtocolObject, Sel};
    use objc2::{ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message, class, define_class, ffi, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSEvent, NSEventModifierFlags, NSEventType, NSFilePromiseProvider, NSFilePromiseProviderDelegate, NSPasteboard, NSPasteboardWriting, NSView, NSWindow,
    };
    use objc2_foundation::{NSArray, NSData, NSError, NSPoint, NSProcessInfo, NSRect, NSString, NSURL};
    use slint::ComponentHandle;
    use slint::platform::{Key, WindowEvent};
    use slint::winit_030::{EventResult, WinitWindowAccessor};

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGWindowListCreateImage(bounds: NSRect, list: u32, window: u32, image: u32) -> *mut c_void;
        static CGRectNull: NSRect;
    }

    fn window() -> Retained<NSWindow> {
        let mtm = MainThreadMarker::new().unwrap();
        let all = NSApplication::sharedApplication(mtm).windows();
        // A window beside the main one is in front of it, also while another program is used.
        let front = NSApplication::sharedApplication(mtm).keyWindow();
        front.or_else(|| all.iter().filter(|w| w.isVisible() && w.frame().size.height > 300.0).last()).expect("the window")
    }

    fn picture(file: &str) {
        let w = window();
        // The window alone, in all its pixels, without its shadow.
        let image = unsafe { CGWindowListCreateImage(CGRectNull, 1 << 3, w.windowNumber() as u32, 1 | 1 << 3) };
        if image.is_null() {
            return println!("no picture");
        }
        unsafe {
            let rep: *mut AnyObject = msg_send![class!(NSBitmapImageRep), alloc];
            let rep: *mut AnyObject = msg_send![rep, initWithCGImage: image.cast::<AnyObject>()];
            let none: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
            let png: Retained<NSData> = msg_send![rep, representationUsingType: 4usize, properties: none];
            let _: bool = msg_send![&png, writeToFile: &*NSString::from_str(file), atomically: false];
        }
        println!("{file}");
    }

    fn mouse(kind: NSEventType, x: f64, y: f64) {
        mouse_with(kind, NSEventModifierFlags::empty(), x, y);
    }

    fn mouse_with(kind: NSEventType, keys: NSEventModifierFlags, x: f64, y: f64) {
        let mtm = MainThreadMarker::new().unwrap();
        let w = window();
        let at = NSPoint::new(x, w.frame().size.height - y);
        let e = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, at, keys, 0.0, w.windowNumber(), None, 0, 1, 1.0,
        );
        NSApplication::sharedApplication(mtm).postEvent_atStart(&e.expect("an event"), false);
    }

    /// Clicks at a place of the screen, where it stays while the window changes.
    fn click_on_screen(kind: NSEventType, at: NSPoint, count: isize) {
        let mtm = MainThreadMarker::new().unwrap();
        let w = window();
        let e = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, w.convertPointFromScreen(at), NSEventModifierFlags::empty(), NSProcessInfo::processInfo().systemUptime(), w.windowNumber(), None, 0, count, 1.0,
        );
        println!("  {kind:?} {count} at {:?}", w.convertPointFromScreen(at));
        NSApplication::sharedApplication(mtm).postEvent_atStart(&e.expect("an event"), false);
    }

    fn frame(when: &str) {
        let w = window();
        println!("  {when}: frame {:?} zoomed {} known as large {}", w.frame(), w.isZoomed(), shown().ui.window().is_maximized());
    }

    fn key(text: slint::SharedString) {
        shown().ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        shown().ui.window().dispatch_event(WindowEvent::KeyReleased { text });
    }

    fn state(what: &str) {
        let a = app();
        let style = shellship_model::settings::peek(|s| s.toolbar.style.id());
        println!("{what}: frames {}, menu {}, sidebar {}, files {}, toolbar {style}", a.frames.top().is_some(), shown().menus.is_open(), a.sidebar.get(), a.tab().chosen().len());
    }

    /// An entry of the menu bar, as the system uses it when it is chosen.
    fn choose(path: &str) {
        let mtm = MainThreadMarker::new().unwrap();
        let (menu, entry) = path.split_once('>').unwrap();
        let find = |m: &objc2_app_kit::NSMenu, title: &str| m.itemArray().iter().position(|i| i.title().to_string() == title);
        let bar = NSApplication::sharedApplication(mtm).mainMenu().expect("a menu bar");
        let Some(n) = find(&bar, menu) else { return println!("no menu {menu}") };
        let menu = bar.itemAtIndex(n as isize).unwrap().submenu().unwrap();
        // As the system asks for its entries when it opens.
        if let Some(d) = menu.delegate() {
            let _: () = unsafe { msg_send![&*d, menuNeedsUpdate: &*menu] };
        }
        if entry == "?" {
            return println!("{:?}", menu.itemArray().iter().map(|i| (i.title().to_string(), i.keyEquivalent().to_string(), i.isEnabled())).collect::<Vec<_>>());
        }
        let Some(n) = find(&menu, entry) else {
            return println!("no entry {entry}: {:?}", menu.itemArray().iter().map(|i| i.title().to_string()).collect::<Vec<_>>());
        };
        println!("{path}: enabled {}", menu.itemAtIndex(n as isize).unwrap().isEnabled());
        menu.performActionForItemAtIndex(n as isize);
    }

    fn select(names: &str) {
        app().tab().set_chosen(names.split(',').map(String::from));
    }

    // ---- files that are dragged ----------------------------------------------------------------------

    struct Files {
        from: Retained<NSPasteboard>,
        source: Option<Retained<AnyObject>>,
        at: NSPoint,
        can: Cell<NSDragOperation>,
    }

    define_class!(
        /// What macOS tells a window about files that are over it.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[ivars = Files]
        struct Info;

        impl Info {
            #[unsafe(method_id(draggingPasteboard))]
            fn from(&self) -> Retained<NSPasteboard> {
                self.ivars().from.clone()
            }
            #[unsafe(method_id(draggingSource))]
            fn source(&self) -> Option<Retained<AnyObject>> {
                self.ivars().source.clone()
            }
            #[unsafe(method(draggingLocation))]
            fn at(&self) -> NSPoint {
                self.ivars().at
            }
            #[unsafe(method(draggingSourceOperationMask))]
            fn can(&self) -> NSDragOperation {
                self.ivars().can.get()
            }
        }
    );

    define_class!(
        /// The drag of macOS, which does not take place.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        struct Session;

        impl Session {
            #[unsafe(method(setDraggingFormation:))]
            fn formation(&self, _as: isize) {}
        }
    );

    thread_local! {
        /// What the program has given to the system.
        static LIFTED: RefCell<(Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>>, Option<Retained<AnyObject>>)> = const { RefCell::new((Vec::new(), None)) };
        static KEYS: Cell<NSEventModifierFlags> = const { Cell::new(NSEventModifierFlags::empty()) };
    }

    extern "C-unwind" fn pressed(_: &AnyClass, _: Sel) -> usize {
        1
    }

    extern "C-unwind" fn keys(_: &AnyClass, _: Sel) -> NSEventModifierFlags {
        KEYS.get()
    }

    extern "C-unwind" fn begin(_: &NSView, _: Sel, items: &NSArray<NSDraggingItem>, event: &NSEvent, source: &AnyObject) -> *mut Session {
        let all: Vec<_> = items.iter().map(|i| unsafe { msg_send![&i, item] }).collect();
        println!("  the system drags {} from {:?}, pictures {:?}", all.len(), event.locationInWindow(), items.iter().map(|i| i.draggingFrame().size.width).collect::<Vec<_>>());
        for i in &all {
            println!("    {i:?}");
        }
        for to in [NSDraggingContext::WithinApplication, NSDraggingContext::OutsideApplication] {
            let can: NSDragOperation = unsafe { msg_send![source, draggingSession: None::<&AnyObject>, sourceOperationMaskForDraggingContext: to] };
            println!("    {to:?}: {can:?}");
        }
        LIFTED.set((all, Some(source.retain())));
        let mtm = MainThreadMarker::new().unwrap();
        let s: Retained<Session> = unsafe { msg_send![super(Session::alloc(mtm).set_ivars(())), init] };
        Retained::autorelease_ptr(s)
    }

    /// The button is down, and a drag that begins ends here.
    fn catch() {
        let set = |class: &AnyClass, name: Sel, does: Imp, types: &std::ffi::CStr| unsafe {
            ffi::class_replaceMethod(std::ptr::from_ref(class).cast_mut(), name, does, types.as_ptr());
        };
        let view = window().contentView().unwrap();
        unsafe {
            set(NSEvent::class().metaclass(), sel!(pressedMouseButtons), std::mem::transmute::<extern "C-unwind" fn(&AnyClass, Sel) -> usize, Imp>(pressed), c"Q@:");
            set(NSEvent::class().metaclass(), sel!(modifierFlags), std::mem::transmute::<extern "C-unwind" fn(&AnyClass, Sel) -> NSEventModifierFlags, Imp>(keys), c"Q@:");
            let does = std::mem::transmute::<extern "C-unwind" fn(&NSView, Sel, &NSArray<NSDraggingItem>, &NSEvent, &AnyObject) -> *mut Session, Imp>(begin);
            set(view.class(), sel!(beginDraggingSessionWithItems:event:source:), does, c"@@:@@@");
        }
    }

    fn row(p: usize, name: &str) -> Option<usize> {
        let t = app().panes()[p].tab();
        (0..).map_while(|n| t.entry(n)).position(|e| e.name == name)
    }

    /// Where this row is, or the free place of the pane.
    fn place(p: usize, name: &str) -> (f32, f32) {
        let a = app();
        let (x, y, w, h) = a.screen().area();
        let x = x + w * if p == 0 { a.share() / 2.0 } else { f32::midpoint(1.0, a.share()) };
        let wanted = (!name.is_empty()).then(|| row(p, name).unwrap_or_else(|| panic!("no {name}")));
        let mut down = (0..h as usize - 40).rev().map(|d| (x, y + d as f32));
        down.find(|at| a.screen().row_at(p, *at) == wanted).expect("a place")
    }

    fn info(at: (f32, f32), what: &str) -> Retained<Info> {
        let mtm = MainThreadMarker::new().unwrap();
        let from = NSPasteboard::pasteboardWithUniqueName();
        from.clearContents();
        let mut source = None;
        if let Some(all) = what.strip_prefix("files:") {
            let all: Vec<_> = all.split(';').map(|p| ProtocolObject::from_retained(NSURL::from_file_path(p).unwrap())).collect();
            from.writeObjects(&NSArray::from_retained_slice(&all));
        } else if let Some(all) = what.strip_prefix("names:") {
            let all: Vec<_> = all.split(';').map(NSString::from_str).collect();
            let _: bool = unsafe { msg_send![&from, setPropertyList: &*NSArray::from_retained_slice(&all), forType: &*NSString::from_str("NSFilenamesPboardType")] };
        } else {
            source = LIFTED.with_borrow(|l| l.1.clone());
        }
        let view = window().contentView().unwrap();
        let at = view.convertPoint_toView(NSPoint::new(at.0.into(), at.1.into()), None);
        let i = Info::alloc(mtm).set_ivars(Files { from, source, at, can: Cell::new(NSDragOperation::Every) });
        unsafe { msg_send![super(i), init] }
    }

    fn over(p: usize, name: &str, what: &str, lets_go: bool) {
        let view = window().contentView().unwrap();
        let i = info(place(p, name), what);
        let says = |can: NSDragOperation, first: bool| -> NSDragOperation {
            i.ivars().can.set(can);
            if first { unsafe { msg_send![&view, draggingEntered: &*i] } } else { unsafe { msg_send![&view, draggingUpdated: &*i] } }
        };
        let every = says(NSDragOperation::Every, true);
        println!("  over pane {p} {name:?}: {every:?}, marked {:?}", app().over.get());
        if !lets_go {
            for can in [NSDragOperation::Copy, NSDragOperation::Move, NSDragOperation::Generic, NSDragOperation::Link] {
                println!("    source allows {can:?}: {:?}", says(can, false));
            }
            let () = unsafe { msg_send![&view, draggingExited: &*i] };
            return println!("    left: marked {:?}", app().over.get());
        }
        let ready: bool = unsafe { msg_send![&view, prepareForDragOperation: &*i] };
        let taken: bool = unsafe { msg_send![&view, performDragOperation: &*i] };
        println!("    ready {ready}, taken {taken}, marked {:?}", app().over.get());
    }

    fn lift(p: usize, name: &str) {
        catch();
        app().panes()[p].tab().set_chosen([name.to_string()]);
        shellship_ui::user::lift(p, row(p, name).unwrap());
    }

    /// The Finder has got these, and says where it wants them.
    fn fetch(to: &str) {
        for p in LIFTED.with_borrow(|l| l.0.clone()) {
            let Ok(p) = p.retain().downcast::<NSFilePromiseProvider>() else { continue };
            let from = p.delegate().unwrap();
            let name = from.filePromiseProvider_fileNameForType(&p, &p.fileType(), MainThreadMarker::new().unwrap()).to_string();
            println!("  promised {name} ({})", p.fileType());
            let to = NSURL::from_file_path(std::path::Path::new(to).join(&name)).unwrap();
            let done = block2::RcBlock::new(move |e: *mut NSError| println!("  written {name}: {:?}", unsafe { e.as_ref() }.map(|e| (e.code(), e.localizedDescription()))));
            from.filePromiseProvider_writePromiseToURL_completionHandler(&p, &to, &done);
        }
    }

    fn end() {
        let source = LIFTED.with_borrow(|l| l.1.clone()).unwrap();
        let () = unsafe { msg_send![&source, draggingSession: None::<&AnyObject>, endedAtPoint: NSPoint::ZERO, operation: NSDragOperation::Copy] };
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let folder = std::path::absolute(&args[0]).unwrap();
        let steps = args[1..].to_vec();
        std::thread::spawn(move || {
            let step = |ms: u64, f: Box<dyn FnOnce() + Send>| {
                std::thread::sleep(Duration::from_millis(ms));
                slint::invoke_from_event_loop(f).unwrap();
            };
            step(3000, Box::new(|| {
                shown().ui.window().on_winit_window_event(|_, e| {
                    if !matches!(e, slint::winit_030::winit::event::WindowEvent::RedrawRequested) {
                        println!("  winit {e:?}");
                    }
                    EventResult::Propagate
                });
                let w = window();
                println!("frame {:?} content {:?} key {} scale {}", w.frame(), w.contentView().unwrap().frame(), w.isKeyWindow(), w.backingScaleFactor());
                state("start");
            }));
            let to = folder.join("start.png").display().to_string();
            step(100, Box::new(move || picture(&to)));
            for (n, what) in steps.into_iter().enumerate() {
                if let Some((x, y)) = what.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                    step(100, Box::new(move || mouse(NSEventType::MouseMoved, x, y)));
                    step(50, Box::new(move || mouse(NSEventType::LeftMouseDown, x, y)));
                    step(50, Box::new(move || mouse(NSEventType::LeftMouseUp, x, y)));
                } else if let Some((x, y)) = what.strip_prefix("double:").and_then(|at| at.split_once(',')).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                    let at = std::sync::Arc::new(std::sync::Mutex::new(NSPoint::ZERO));
                    let place = at.clone();
                    step(100, Box::new(move || {
                        frame("before");
                        let w = window();
                        *place.lock().unwrap() = w.convertPointToScreen(NSPoint::new(x, w.frame().size.height - y));
                        mouse(NSEventType::MouseMoved, x, y);
                    }));
                    for (kind, count) in [(NSEventType::LeftMouseDown, 1), (NSEventType::LeftMouseUp, 1), (NSEventType::LeftMouseDown, 2), (NSEventType::LeftMouseUp, 2)] {
                        let at = at.clone();
                        step(60, Box::new(move || click_on_screen(kind, *at.lock().unwrap(), count)));
                    }
                    step(800, Box::new(|| frame("after")));
                    // The hand does not stay still.
                    for n in 1..=5 {
                        let at = at.clone();
                        step(60, Box::new(move || {
                            let at = *at.lock().unwrap();
                            click_on_screen(NSEventType::MouseMoved, NSPoint::new(at.x + 2.0 * n as f64, at.y - n as f64), 0);
                        }));
                    }
                    step(1200, Box::new(|| frame("after the pointer has moved")));
                } else if let Some((x, y)) = what.strip_prefix("right:").and_then(|at| at.split_once(',')).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                    step(100, Box::new(move || mouse(NSEventType::MouseMoved, x, y)));
                    step(50, Box::new(move || mouse(NSEventType::RightMouseDown, x, y)));
                    step(50, Box::new(move || mouse(NSEventType::RightMouseUp, x, y)));
                } else if let Some((x, y)) = what.strip_prefix("control:").and_then(|at| at.split_once(',')).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                    step(100, Box::new(move || mouse(NSEventType::MouseMoved, x, y)));
                    step(50, Box::new(move || mouse_with(NSEventType::LeftMouseDown, NSEventModifierFlags::Control, x, y)));
                    step(50, Box::new(move || mouse_with(NSEventType::LeftMouseUp, NSEventModifierFlags::Control, x, y)));
                } else if let Some((x, y)) = what.strip_prefix("move:").and_then(|at| at.split_once(',')).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                    // Only the pointer.
                    step(1000, Box::new(move || {
                        let w = window();
                        let has = w.firstResponder().map(|r| r.class().name().to_string_lossy().into_owned());
                        println!("  {}: key {}, keyboard {has:?}", w.title(), w.isKeyWindow());
                        mouse(NSEventType::MouseMoved, x, y);
                    }));
                } else if let Some(text) = what.strip_prefix("type:").map(String::from) {
                    step(100, Box::new(move || text.chars().for_each(|c| key(c.into()))));
                } else if let Some(name) = what.strip_prefix("key:") {
                    let k = if name == "Return" { Key::Return } else { Key::Escape };
                    step(100, Box::new(move || key(k.into())));
                } else if let Some((w, h)) = what.strip_prefix("size:").and_then(|s| s.split_once(',')).and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))) {
                    step(100, Box::new(move || shown().ui.window().set_size(slint::LogicalSize::new(w, h))));
                } else if let Some(names) = what.strip_prefix("select:").map(String::from) {
                    step(100, Box::new(move || {
                        while let Some(o) = app().frames.top() {
                            app().frames.close(&o);
                        }
                        app().end_toast(None);
                        select(&names);
                    }));
                } else if let Some(ms) = what.strip_prefix("wait:") {
                    step(ms.parse().unwrap(), Box::new(|| ()));
                } else if let Some((p, to)) = what.strip_prefix("go:").and_then(|s| s.split_once(',')).map(|(p, to)| (p.parse::<usize>().unwrap(), to.to_string())) {
                    step(100, Box::new(move || drop(app().panes()[p].open(shellship_model::vfs::Location::from_uri(&to).expect("a place")))));
                } else if let Some((how, (p, (name, files)))) =
                    what.split_once(':').filter(|(how, _)| ["over", "drop", "shift-drop"].contains(how)).and_then(|(how, s)| Some((how.to_string(), s.split_once(',').map(|(p, s)| (p.parse::<usize>().unwrap(), s.split_once('=').unwrap()))?)))
                {
                    let (name, files) = (name.to_string(), files.to_string());
                    step(100, Box::new(move || {
                        catch();
                        KEYS.set(if how == "shift-drop" { NSEventModifierFlags::Shift } else { NSEventModifierFlags::empty() });
                        over(p, &name, &files, how != "over");
                    }));
                } else if let Some((p, name)) = what.strip_prefix("lift:").and_then(|s| s.split_once(',')).map(|(p, n)| (p.parse::<usize>().unwrap(), n.to_string())) {
                    step(100, Box::new(move || lift(p, &name)));
                } else if let Some(to) = what.strip_prefix("fetch:").map(String::from) {
                    step(100, Box::new(move || fetch(&to)));
                } else if what == "end" {
                    step(100, Box::new(end));
                } else {
                    let what = what.clone();
                    step(100, Box::new(move || choose(&what)));
                }
                step(if what.contains('>') { 1500 } else { 400 }, Box::new(move || {
                    state(&format!("after {what}"));
                    let a = app();
                    if let Some(o) = a.frames.top() {
                        println!("  window: {}", o.frame.view().title);
                    }
                    println!("  message: {:?}", shown().ui.get_toast());
                }));
                let to = folder.join(format!("step-{:02}.png", n + 1)).display().to_string();
                step(50, Box::new(move || picture(&to)));
            }
            step(100, Box::new(|| std::process::exit(0)));
        });
        shellship_desktop::start::program(std::env::var_os("SHELLSHIP_OPEN")).unwrap();
    }
}
