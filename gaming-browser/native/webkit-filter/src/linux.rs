#![allow(unsafe_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CString, c_void};
use std::path::Path;
use std::ptr;
use std::sync::Arc;

use webkit2gtk::glib::{self, translate::ToGlibPtr};
use webkit2gtk::{WebView, WebViewExt};
use webkit2gtk_sys as ffi;

thread_local! {
    static STORE: RefCell<*mut ffi::WebKitUserContentFilterStore> = const { RefCell::new(ptr::null_mut()) };
    static FILTERS: RefCell<HashMap<String, *mut ffi::WebKitUserContentFilter>> =
        RefCell::new(HashMap::new());
}

struct Pending {
    store: *mut ffi::WebKitUserContentFilterStore,
    json: Arc<str>,
    manager: *mut ffi::WebKitUserContentManager,
    id: String,
    done: Box<dyn FnOnce(bool)>,
}

/// Ersetzt alle Filter der Webview durch `rules = (Kennung, JSON)` bzw. entfernt sie bei `None`.
/// `done(true)` wird im Hauptthread aufgerufen, sobald der Filter wirksam ist (bzw. wenn keine
/// Regeln gewünscht sind). `done(false)` heißt: Filter konnte nicht installiert werden, die Seite
/// wäre ungefiltert – der Aufrufer entscheidet, ob er trotzdem lädt (fail-open) oder nicht.
pub fn apply(
    view: &WebView,
    store_dir: &Path,
    rules: Option<(String, Arc<str>)>,
    done: impl FnOnce(bool) + 'static,
) {
    let Some(manager) = view.user_content_manager() else {
        done(rules.is_none());
        return;
    };
    let manager_ptr: *mut ffi::WebKitUserContentManager = manager.to_glib_none().0;

    // SAFETY: `manager_ptr` stammt von einem lebenden GObject der Webview.
    unsafe { ffi::webkit_user_content_manager_remove_all_filters(manager_ptr) };

    let Some((id, json)) = rules else {
        done(true);
        return;
    };

    if let Some(filter) = FILTERS.with(|f| f.borrow().get(&id).copied()) {
        // SAFETY: Filter wurde mit eigener Referenz im Cache gehalten.
        unsafe { ffi::webkit_user_content_manager_add_filter(manager_ptr, filter) };
        done(true);
        return;
    }

    let store = STORE.with(|cell| {
        let mut store = cell.borrow_mut();
        if store.is_null() {
            let _ = std::fs::create_dir_all(store_dir);
            if let Ok(path) = CString::new(store_dir.to_string_lossy().as_bytes()) {
                // SAFETY: `path` ist gültig und nullterminiert; WebKit kopiert den Pfad.
                *store = unsafe { ffi::webkit_user_content_filter_store_new(path.as_ptr()) };
            }
        }
        *store
    });
    let Ok(c_id) = CString::new(id.clone()) else {
        done(false);
        return;
    };
    if store.is_null() {
        done(false);
        return;
    }

    let pending = Box::new(Pending {
        store,
        manager: manager_ptr,
        id,
        json,
        done: Box::new(done),
    });
    // SAFETY: Manager wird für die Dauer der asynchronen Operation referenziert und am Ende
    // wieder freigegeben; `pending` wird in genau einem Callback-Zweig zurückgenommen.
    // Zuerst den fertig übersetzten Filter von der Platte laden – das spart Sekunden.
    unsafe {
        glib::gobject_ffi::g_object_ref(manager_ptr.cast());
        ffi::webkit_user_content_filter_store_load(
            store,
            c_id.as_ptr(),
            ptr::null_mut(),
            Some(on_loaded),
            Box::into_raw(pending).cast::<c_void>(),
        );
    }
}

unsafe extern "C" fn on_loaded(
    source: *mut glib::gobject_ffi::GObject,
    result: *mut webkit2gtk::gio::ffi::GAsyncResult,
    data: *mut c_void,
) {
    let mut error: *mut glib::ffi::GError = ptr::null_mut();
    // SAFETY: Argumente stammen direkt aus dem GIO-Callback.
    let filter = unsafe {
        ffi::webkit_user_content_filter_store_load_finish(source.cast(), result.cast(), &mut error)
    };
    // SAFETY: `data` stammt aus `Box::into_raw` in `apply`.
    let pending = unsafe { Box::from_raw(data.cast::<Pending>()) };
    if !filter.is_null() {
        finish(*pending, filter);
        return;
    }
    if !error.is_null() {
        // SAFETY: Fehler gehört uns. „Noch nicht vorhanden“ ist der Normalfall.
        unsafe { glib::ffi::g_error_free(error) };
    }
    let Ok(c_id) = CString::new(pending.id.clone()) else {
        finish(*pending, ptr::null_mut());
        return;
    };
    let bytes = glib::Bytes::from_owned(pending.json.as_bytes().to_vec());
    let store = pending.store;
    // SAFETY: Store lebt für die ganze Programmlaufzeit; `pending` wird in `on_saved` zurückgenommen.
    unsafe {
        ffi::webkit_user_content_filter_store_save(
            store,
            c_id.as_ptr(),
            bytes.to_glib_none().0,
            ptr::null_mut(),
            Some(on_saved),
            Box::into_raw(pending).cast::<c_void>(),
        );
    }
}

unsafe extern "C" fn on_saved(
    source: *mut glib::gobject_ffi::GObject,
    result: *mut webkit2gtk::gio::ffi::GAsyncResult,
    data: *mut c_void,
) {
    // SAFETY: `data` stammt aus `Box::into_raw` in `apply` und wird nur hier zurückgenommen.
    let pending = unsafe { Box::from_raw(data.cast::<Pending>()) };
    let mut error: *mut glib::ffi::GError = ptr::null_mut();
    // SAFETY: Argumente stammen direkt aus dem GIO-Callback.
    let filter = unsafe {
        ffi::webkit_user_content_filter_store_save_finish(source.cast(), result.cast(), &mut error)
    };
    if filter.is_null() && !error.is_null() {
        // SAFETY: Fehler gehört uns und wird freigegeben.
        unsafe { glib::ffi::g_error_free(error) };
    }
    finish(*pending, filter);
}

/// Hängt den Filter (falls vorhanden) an und meldet das Ergebnis.
fn finish(pending: Pending, filter: *mut ffi::WebKitUserContentFilter) {
    let ok = !filter.is_null();
    if ok {
        // SAFETY: Manager ist durch unsere Referenz noch gültig; Filter-Referenz geht in den Cache.
        unsafe { ffi::webkit_user_content_manager_add_filter(pending.manager, filter) };
        FILTERS.with(|f| {
            f.borrow_mut().insert(pending.id.clone(), filter);
        });
    } else {
        eprintln!("Shields: Filter konnte nicht geladen werden");
    }
    // SAFETY: gibt die in `apply` genommene Referenz frei.
    unsafe { glib::gobject_ffi::g_object_unref(pending.manager.cast()) };
    (pending.done)(ok);
}
