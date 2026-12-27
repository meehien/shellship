//! Files on a server, for KDE's file managers: they know what KDE's Ark drags. That names an object on the session bus, and the
//! program that the files are dropped on tells it the folder to put them in.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use shellship_ui::system::{Gift, bring_all};

const INTERFACE: &str = "<node><interface name='org.kde.ark.DndExtract'><method name='extractSelectedFilesTo'><arg type='s' direction='in'/></method></interface></node>";

/// The object of one drag. It is gone with this.
pub struct Extract {
    bus: gio::DBusConnection,
    id: Option<gio::RegistrationId>,
    path: String,
}

impl Extract {
    /// None: there is no session bus.
    pub fn new(all: Vec<Gift>) -> Option<Extract> {
        thread_local!(static DRAGS: Cell<u32> = const { Cell::new(0) });
        let path = format!("/DndExtract/{}", DRAGS.replace(DRAGS.get() + 1));
        let bus = gio::Application::default()?.dbus_connection()?;
        let info = gio::DBusNodeInfo::for_xml(INTERFACE).ok()?.lookup_interface("org.kde.ark.DndExtract")?;
        let all = RefCell::new(Some(all));
        let asked = move |_: gio::DBusConnection, _: Option<&str>, _: &str, _: Option<&str>, _: &str, folder: glib::Variant, call: gio::DBusMethodInvocation| {
            // Any program of the user can ask: once, and only for a folder that is there.
            let to = folder.try_child_get::<String>(0).ok().flatten().map(PathBuf::from).filter(|f| f.is_absolute() && f.is_dir());
            let Some((to, all)) = to.and_then(|to| Some((to, all.take()?))) else { return call.return_error(gio::DBusError::InvalidArgs, "") };
            // The other program waits for the answer.
            call.return_value(None);
            bring_all(all, &to);
        };
        let id = bus.register_object(&path, &info).method_call(asked).build().ok()?;
        Some(Extract { bus, id: Some(id), path })
    }

    /// What says to the other program where the object is.
    pub fn forms(&self) -> [gdk::ContentProvider; 2] {
        let name = self.bus.unique_name().unwrap_or_default();
        [("service", name.as_str()), ("path", &self.path)].map(|(what, text)| gdk::ContentProvider::for_bytes(&format!("application/x-kde-ark-dndextract-{what}"), &glib::Bytes::from(text.as_bytes())))
    }

    /// They were let go: some programs ask only after that.
    pub fn end_soon(self) {
        glib::timeout_add_local_once(Duration::from_secs(5), move || drop(self));
    }
}

impl Drop for Extract {
    fn drop(&mut self) {
        if let Some(id) = self.id.take() {
            let _ = self.bus.unregister_object(id);
        }
    }
}
