//! macOS: "Thoát" in the Dock and log out end the app without its menu. GPUI does not say when,
//! so its application delegate gets the method that AppKit asks first.

use std::cell::OnceCell;

use gpui_kit::App;
use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::sel;

use crate::leaving::{self, Ending};

/// `NSApplicationTerminateReply`.
const CANCEL: usize = 0;
const NOW: usize = 1;

thread_local! {
    /// AppKit asks on the main thread, where `install` ran.
    static ENDING: OnceCell<Ending> = const { OnceCell::new() };
}

extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
    let may = ENDING.with(|ending| ending.get().is_none_or(Ending::may_end));
    if may { NOW } else { CANCEL }
}

pub fn install(cx: &mut App) {
    let Some(delegate) = AnyClass::get(c"GPUIApplicationDelegate") else {
        tracing::error!("no application delegate: the Dock can end the app during a write");
        return;
    };
    let ending = leaving::ending(cx);
    ENDING.with(|kept| {
        let _ = kept.set(ending);
    });
    // SAFETY: the function has the signature the encoding tells: an unsigned long, from the
    // object, the selector and the sender. Adding a method to a registered class is allowed.
    let added = unsafe {
        let method = std::mem::transmute::<
            extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize,
            Imp,
        >(should_terminate);
        class_addMethod(
            std::ptr::from_ref(delegate).cast_mut(),
            sel!(applicationShouldTerminate:),
            method,
            c"Q@:@".as_ptr(),
        )
    };
    if !added.as_bool() {
        tracing::error!("the Dock can end the app during a write: the method is taken");
    }
}
