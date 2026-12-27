//! Files on their way with the pointer: into the window, and out of it to other programs.

use std::cell::{Cell, RefCell};
use std::ffi::CString;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::ptr::{NonNull, null_mut};
use std::rc::Rc;
use std::time::Duration;

use block2::{DynBlock, RcBlock};
use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message, class, define_class, ffi, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSDragOperation, NSDraggingContext, NSDraggingFormation, NSDraggingInfo, NSDraggingItem, NSDraggingSession, NSDraggingSource, NSEvent, NSEventModifierFlags, NSEventType, NSFilePromiseProvider,
    NSFilePromiseProviderDelegate, NSFilePromiseReceiver, NSImage, NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardURLReadingFileURLsOnlyKey, NSPasteboardWriting, NSView, NSWindow, NSWorkspace,
};
use objc2_foundation::{NSArray, NSCocoaErrorDomain, NSDictionary, NSError, NSLocalizedDescriptionKey, NSNumber, NSOperationQueue, NSPoint, NSRect, NSSize, NSString, NSURL, ns_string};
use shellship_ui::system::Gift;
use shellship_ui::user;
use slint::winit_030::winit::raw_window_handle::HasWindowHandle;

// ---- into the window ---------------------------------------------------------------------------

type Info = ProtocolObject<dyn NSDraggingInfo>;

/// Files can be let go on this window. winit takes them for the window, but never says where the pointer is, and only knows files that
/// have a path. macOS asks the view under the pointer first, so the view of winit gets the methods of a destination: a view of our own
/// above it would also be in the way of the mouse. The other windows have views of the same class and take nothing, because a view is
/// asked only when it has been registered.
pub fn accept(window: &NSWindow) {
    thread_local! {
        static WINDOW: Cell<isize> = const { Cell::new(0) };
    }
    let Some(view) = window.contentView().filter(|_| WINDOW.replace(window.windowNumber()) != window.windowNumber()) else { return };
    window.unregisterDraggedTypes();
    let add = |name: Sel, does: Imp, gives: Encoding, takes: &str| {
        let types = CString::new(format!("{gives}@:{takes}")).expect("no zero");
        // SAFETY: the types are those of the function, and the class lives as long as the program.
        unsafe { ffi::class_replaceMethod(std::ptr::from_ref::<AnyClass>(view.class()).cast_mut(), name, does, types.as_ptr()) };
    };
    // SAFETY: only the type of the pointer changes, and `add` says what it was.
    unsafe {
        let does = std::mem::transmute::<extern "C-unwind" fn(&NSView, Sel, &Info) -> NSDragOperation, Imp>(moved);
        add(sel!(draggingEntered:), does, NSDragOperation::ENCODING, "@");
        add(sel!(draggingUpdated:), does, NSDragOperation::ENCODING, "@");
        add(sel!(draggingExited:), std::mem::transmute::<extern "C-unwind" fn(&NSView, Sel, *mut AnyObject), Imp>(left), Encoding::Void, "@");
        add(sel!(prepareForDragOperation:), std::mem::transmute::<extern "C-unwind" fn(&NSView, Sel, *mut AnyObject) -> Bool, Imp>(ready), Bool::ENCODING, "@");
        add(sel!(performDragOperation:), std::mem::transmute::<extern "C-unwind" fn(&NSView, Sel, &Info) -> Bool, Imp>(let_go), Bool::ENCODING, "@");
        add(sel!(wantsPeriodicDraggingUpdates), std::mem::transmute::<extern "C-unwind" fn(&NSView, Sel) -> Bool, Imp>(periodic), Bool::ENCODING, "");
    }
    // SAFETY: a constant of the system.
    let mut types = vec![unsafe { NSPasteboardTypeFileURL }.retain(), old_names().retain()];
    types.extend(NSFilePromiseReceiver::readableDraggedTypes().iter());
    view.registerForDraggedTypes(&NSArray::from_retained_slice(&types));
}

/// What programs from before the file URLs give: a list of paths.
fn old_names() -> &'static NSString {
    ns_string!("NSFilenamesPboardType")
}

/// The answer changes only with the pointer and the keys, which macOS tells anyway.
extern "C-unwind" fn periodic(_view: &NSView, _: Sel) -> Bool {
    Bool::NO
}

/// Files are over the window, also when they have just come.
extern "C-unwind" fn moved(view: &NSView, _: Sel, info: &Info) -> NSDragOperation {
    let does = operation(info);
    let takes = user::over(None, (does != NSDragOperation::None).then(|| place(view, info)));
    if takes { does } else { NSDragOperation::None }
}

extern "C-unwind" fn left(_view: &NSView, _: Sel, _info: *mut AnyObject) {
    user::over(None, None);
}

extern "C-unwind" fn ready(_view: &NSView, _: Sel, _info: *mut AnyObject) -> Bool {
    Bool::YES
}

extern "C-unwind" fn let_go(view: &NSView, _: Sel, info: &Info) -> Bool {
    let (at, is_move) = (place(view, info), operation(info) == NSDragOperation::Move);
    if info.draggingSource().is_some_and(|s| s.downcast_ref::<Source>().is_some()) {
        user::drop_files(&[], at, is_move);
        return Bool::YES;
    }
    let (files, promised) = given(&info.draggingPasteboard());
    if files.is_empty() {
        // Those that are still to come go to this place without its mark.
        user::over(None, None);
    } else {
        user::drop_files(&files, at, is_move);
    }
    Bool::new(if promised.is_empty() { !files.is_empty() } else { receive(&promised, at) })
}

/// In the window, from its top left corner, as the view of winit counts.
fn place(view: &NSView, info: &Info) -> (f32, f32) {
    let at = view.convertPoint_fromView(info.draggingLocation(), None);
    (at.x as f32, at.y as f32)
}

/// They are copied. With Shift they are moved, and when the other program allows nothing else: with Command macOS makes it so.
fn operation(info: &Info) -> NSDragOperation {
    let can = info.draggingSourceOperationMask();
    let can_move = can.intersects(NSDragOperation::Move | NSDragOperation::Generic);
    let shift = NSEvent::modifierFlags_class().contains(NSEventModifierFlags::Shift);
    match can.contains(NSDragOperation::Copy) {
        true if !(shift && can_move) => NSDragOperation::Copy,
        _ if can_move => NSDragOperation::Move,
        _ => NSDragOperation::None,
    }
}

/// The files that have a path, and those that their program has yet to write.
fn given(from: &NSPasteboard) -> (Vec<PathBuf>, Vec<Retained<NSFilePromiseReceiver>>) {
    // Each thing becomes the first of these that it can be: a file that is there is not written again.
    let kinds = NSArray::from_slice(&[NSURL::class(), NSFilePromiseReceiver::class()]);
    let yes = NSNumber::new_bool(true);
    // SAFETY: both classes can be read from there, and the option is a yes or no.
    let all = unsafe { from.readObjectsForClasses_options(&kinds, Some(&NSDictionary::from_slices(&[NSPasteboardURLReadingFileURLsOnlyKey], &[&**yes as &AnyObject]))) };
    let (mut files, mut promised) = (Vec::new(), Vec::new());
    for one in all.iter().flat_map(|a| a.iter()) {
        match one.downcast::<NSURL>() {
            Ok(url) => files.extend(url.to_file_path()),
            Err(one) => promised.extend(one.downcast::<NSFilePromiseReceiver>()),
        }
    }
    if files.is_empty() && promised.is_empty() {
        let names = from.propertyListForType(old_names()).and_then(|l| l.downcast::<NSArray>().ok());
        files.extend(names.iter().flat_map(|l| l.iter()).filter_map(|n| n.downcast::<NSString>().ok()).map(|n| PathBuf::from(n.to_string())));
    }
    (files, promised)
}

/// Let the other program write its files into a folder of their own, and take them from there. They are moved, so that nothing stays
/// but an empty folder, which macOS removes with the others in that place.
fn receive(all: &[Retained<NSFilePromiseReceiver>], at: (f32, f32)) -> bool {
    let new = |n: u32| std::env::temp_dir().join(format!("shellship-{}-{n}", std::process::id()));
    let Some(url) = (0..1000).map(new).find(|d| std::fs::DirBuilder::new().mode(0o700).create(d).is_ok()).and_then(NSURL::from_directory_path) else { return false };
    let (open, files) = (Rc::new(Cell::new(0)), Rc::new(RefCell::new(Vec::new())));
    for r in all {
        let (left, files) = (open.clone(), files.clone());
        let one = RcBlock::new(move |file: NonNull<NSURL>, error: *mut NSError| {
            if error.is_null() {
                // SAFETY: macOS gives a valid address.
                files.borrow_mut().extend(unsafe { file.as_ref() }.to_file_path());
            }
            left.set(left.get() - 1);
            if left.get() == 0 && !files.borrow().is_empty() {
                user::drop_files(&files.take(), at, true);
            }
        });
        // SAFETY: there are no options. The block runs on this thread, after this function.
        unsafe { r.receivePromisedFilesAtDestination_options_operationQueue_reader(&url, &NSDictionary::new(), &NSOperationQueue::mainQueue(), &one) };
        // Only now it knows the names. Old programs promise several files at once.
        open.set(open.get() + r.fileNames().len().max(1));
    }
    true
}

// ---- to other programs -------------------------------------------------------------------------

struct Way {
    view: Retained<NSView>,
    ended: Cell<Option<Box<dyn FnOnce()>>>,
}

define_class!(
    /// The window that our files come from.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ShellShipSource"]
    #[ivars = Way]
    struct Source;

    unsafe impl NSObjectProtocol for Source {}

    unsafe impl NSDraggingSource for Source {
        /// Other programs get a copy.
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn allowed(&self, _session: &NSDraggingSession, to: NSDraggingContext) -> NSDragOperation {
            if to == NSDraggingContext::WithinApplication { NSDragOperation::Copy | NSDragOperation::Move | NSDragOperation::Generic } else { NSDragOperation::Copy }
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn ended(&self, _session: &NSDraggingSession, at: NSPoint, _done: NSDragOperation) {
            let Some(ended) = self.ivars().ended.take() else { return };
            // macOS has kept the end of the click for itself. Without it the window would go on dragging with the button up.
            let view = &self.ivars().view;
            if let Some(e) = view.window().and_then(|w| mouse(&w, NSEventType::LeftMouseUp, w.convertPointFromScreen(at))) {
                view.mouseUp(&e);
            }
            slint::Timer::single_shot(Duration::ZERO, ended);
        }
    }
);

define_class!(
    /// A file on a server: it is copied to where the other program wants it when that asks for it.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ShellShipPromise"]
    #[ivars = Gift]
    struct Promise;

    unsafe impl NSObjectProtocol for Promise {}

    unsafe impl NSFilePromiseProviderDelegate for Promise {
        #[unsafe(method_id(filePromiseProvider:fileNameForType:))]
        fn name(&self, _from: &NSFilePromiseProvider, _kind: &NSString) -> Retained<NSString> {
            NSString::from_str(&self.ivars().name)
        }

        #[unsafe(method(filePromiseProvider:writePromiseToURL:completionHandler:))]
        fn write(&self, _from: &NSFilePromiseProvider, to: &NSURL, done: &DynBlock<dyn Fn(*mut NSError)>) {
            let (done, to) = (done.copy(), to.to_file_path().unwrap_or_default());
            let name = to.file_name().unwrap_or_default().to_string_lossy();
            self.ivars().bring(to.parent().unwrap_or(Path::new("/")), &name, move |end| match end {
                Ok(()) => done.call((null_mut(),)),
                Err(why) => done.call((Retained::as_ptr(&failed(&why)).cast_mut(),)),
            });
        }

        /// The transfers belong to the thread of the interface. It only starts them.
        #[unsafe(method_id(operationQueueForFilePromiseProvider:))]
        fn queue(&self, _from: &NSFilePromiseProvider) -> Retained<NSOperationQueue> {
            NSOperationQueue::mainQueue()
        }
    }
);

/// For the other program. Without a text the user has stopped it, and nobody has to say so.
fn failed(why: &str) -> Retained<NSError> {
    const WRITE_UNKNOWN: isize = 512;
    const USER_CANCELLED: isize = 3072;
    let text = NSString::from_str(why);
    // SAFETY: the text is what this key is for.
    unsafe {
        let info = NSDictionary::from_slices(&[NSLocalizedDescriptionKey], &[&*text as &AnyObject]);
        NSError::errorWithDomain_code_userInfo(NSCocoaErrorDomain, if why.is_empty() { USER_CANCELLED } else { WRITE_UNKNOWN }, (!why.is_empty()).then_some(&*info))
    }
}

/// An event of the left button at a place of the window.
fn mouse(window: &NSWindow, kind: NSEventType, at: NSPoint) -> Option<Retained<NSEvent>> {
    NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(kind, at, NSEvent::modifierFlags_class(), 0.0, window.windowNumber(), None, 0, 1, 0.0)
}

/// What macOS calls this kind of file, by the end of its name.
fn kind(g: &Gift) -> Retained<NSString> {
    if g.folder {
        return ns_string!("public.folder").retain();
    }
    let end = Path::new(&g.name).extension().map(|e| NSString::from_str(&e.to_string_lossy()));
    // SAFETY: the types of UTType.h. AppKit brings the class.
    let found: Option<Retained<AnyObject>> = end.and_then(|e| unsafe { msg_send![class!(UTType), typeWithFilenameExtension: &*e] });
    found.map_or_else(|| ns_string!("public.data").retain(), |t| unsafe { msg_send![&t, identifier] })
}

/// As the Finder shows the file in a list.
#[allow(deprecated)] // The new name needs the class of another framework.
fn icon(g: &Gift) -> Retained<NSImage> {
    let system = NSWorkspace::sharedWorkspace();
    let i = g.path.as_ref().map_or_else(|| system.iconForFileType(&kind(g)), |p| system.iconForFile(&NSString::from_str(&p.to_string_lossy())));
    i.setSize(NSSize::new(ICON, ICON));
    i
}

const ICON: f64 = 32.0;
/// More files than these are only a number beside the pointer: a picture of its own for each of thousands takes seconds.
const PICTURES: usize = 10;

fn promise(g: Gift, mtm: MainThreadMarker) -> Retained<NSFilePromiseProvider> {
    let kind = kind(&g);
    let p = Promise::alloc(mtm).set_ivars(g);
    let p: Retained<Promise> = unsafe { msg_send![super(p), init] };
    let from = NSFilePromiseProvider::initWithFileType_delegate(NSFilePromiseProvider::alloc(), &kind, ProtocolObject::from_ref(&*p));
    // It does not keep its delegate, but this.
    unsafe { from.setUserInfo(Some(&p)) };
    from
}

/// Give files to other programs: from now on macOS drags them, until the button is let go.
pub fn drag(window: &impl HasWindowHandle, all: Vec<Gift>, ended: Box<dyn FnOnce()>) -> Result<(), String> {
    thread_local! {
        /// The last ones: the Finder asks for files of a server after they have been let go.
        static LAST: RefCell<(Option<Retained<Source>>, Vec<Retained<NSFilePromiseProvider>>)> = const { RefCell::new((None, Vec::new())) };
    }
    let place = MainThreadMarker::new().and_then(|mtm| super::mac_window::native(window).and_then(|w| Some((w.contentView()?, w, mtm))));
    // The button can be up again by now, and then macOS would never end it.
    let Some((view, window, mtm)) = place.filter(|_| NSEvent::pressedMouseButtons() & 1 == 1) else {
        ended();
        return Ok(());
    };
    let now = NSApplication::sharedApplication(mtm).currentEvent().filter(|e| e.r#type() == NSEventType::LeftMouseDragged && e.windowNumber() == window.windowNumber());
    let Some(event) = now.or_else(|| mouse(&window, NSEventType::LeftMouseDragged, window.mouseLocationOutsideOfEventStream())) else {
        ended();
        return Ok(());
    };
    let at = view.convertPoint_fromView(event.locationInWindow(), None);
    let frame = NSRect::new(NSPoint::new(at.x - ICON / 2.0, at.y - ICON / 2.0), NSSize::new(ICON, ICON));
    let (mut items, mut promised, mut picture) = (Vec::new(), Vec::new(), None);
    for (n, g) in all.into_iter().enumerate() {
        if n < PICTURES {
            picture = Some(icon(&g));
        }
        let what: Retained<ProtocolObject<dyn NSPasteboardWriting>> = match &g.path {
            Some(p) => {
                let Some(url) = (if g.folder { NSURL::from_directory_path(p) } else { NSURL::from_file_path(p) }) else { continue };
                ProtocolObject::from_retained(url)
            }
            None => {
                promised.push(promise(g, mtm));
                ProtocolObject::from_retained(promised[promised.len() - 1].clone())
            }
        };
        let i = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), &what);
        // SAFETY: a picture is what it can show.
        unsafe { i.setDraggingFrame_contents(frame, picture.as_deref().map(|p| p as &AnyObject)) };
        items.push(i);
    }
    let source = Source::alloc(mtm).set_ivars(Way { view: view.clone(), ended: Cell::new(Some(ended)) });
    let source: Retained<Source> = unsafe { msg_send![super(source), init] };
    let session = view.beginDraggingSessionWithItems_event_source(&NSArray::from_retained_slice(&items), &event, ProtocolObject::from_ref(&*source));
    // One upon the other with their number, as the Finder does.
    session.setDraggingFormation(NSDraggingFormation::Stack);
    LAST.set((Some(source), promised));
    Ok(())
}
