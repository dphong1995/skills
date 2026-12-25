//! Accessibility (AX): the permission, Chrome's "Allow remote debugging?" dialog, its automation infobar and bringing an
//! app to the front.
//! Every call that reads or acts on another app blocks for up to 1 s: keep them off the main thread.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFRetained, CFRunLoop, CFRunLoopMode, CFRunLoopSource,
    CFString, CFType, kCFRunLoopCommonModes,
};

/// An `AXUIElementRef`: a CF object, so it is held and released as a plain `CFType`.
type Element = CFRetained<CFType>;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    static kAXTrustedCheckOptionPrompt: &'static CFString;

    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: &CFDictionary<CFString, CFBoolean>) -> u8;
    fn AXUIElementCreateSystemWide() -> *mut CFType;
    fn AXUIElementCreateApplication(pid: i32) -> *mut CFType;
    fn AXUIElementSetMessagingTimeout(element: &CFType, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: &CFType,
        attribute: &CFString,
        value: *mut *const c_void,
    ) -> i32;
    fn AXUIElementSetAttributeValue(element: &CFType, attribute: &CFString, value: &CFType) -> i32;
    fn AXUIElementPerformAction(element: &CFType, action: &CFString) -> i32;
    fn AXObserverCreate(pid: i32, callback: ObserverCallback, observer: *mut *const c_void) -> i32;
    fn AXObserverAddNotification(
        observer: &CFType,
        element: &CFType,
        notification: &CFString,
        refcon: *mut c_void,
    ) -> i32;
    fn AXObserverGetRunLoopSource(observer: &CFType) -> *mut CFRunLoopSource;
}

type ObserverCallback = extern "C" fn(*const c_void, *const c_void, *const c_void, *mut c_void);

const SUCCESS: i32 = 0;
/// `kAXErrorInvalidUIElement`: what the element stood for no longer exists.
const INVALID_ELEMENT: i32 = -25202;
const TIMEOUT_SECS: f32 = 1.0;
/// Levels below a window that are searched.
const MAX_DEPTH: usize = 12;
const DIALOG_TEXT: &str = "Allow remote debugging?";
const BUTTON_TITLE: &str = "Allow";
/// The button beside `Allow`: without it the text is a page or window title, not the dialog.
const CANCEL_TITLE: &str = "Cancel";
const INFOBAR_TEXT: &str = "Chrome is being controlled by automated test software";
const CLOSE_TITLE: &str = "Close";
const INFOBAR_SUBROLE: &str = "AXApplicationAlertDialog";
/// Parents above the infobar's text that may be that dialog.
const INFOBAR_PARENTS: usize = 4;
/// Levels below the dialog that are searched for its close button.
const CLOSE_DEPTH: usize = 4;
/// Set while an infobar without a close button is in sight, so it is reported once.
static NO_CLOSE_REPORTED: AtomicBool = AtomicBool::new(false);

/// Whether this process has the Accessibility permission.
pub fn trusted() -> bool {
    // SAFETY: no arguments.
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Shows the macOS prompt that asks for the Accessibility permission, when it is not granted yet.
pub fn request_trust() {
    // SAFETY: a constant string of the framework.
    let key = unsafe { kAXTrustedCheckOptionPrompt };
    let options = CFDictionary::from_slices(&[key], &[CFBoolean::new(true)]);
    // SAFETY: the dictionary holds the documented key with a boolean value.
    unsafe { AXIsProcessTrustedWithOptions(&options) };
}

/// Takes ownership of a `+1` reference returned by a `Create` or `Copy` function.
fn owned(pointer: *const c_void) -> Option<Element> {
    let pointer = NonNull::new(pointer.cast_mut().cast::<CFType>())?;
    // SAFETY: the pointer is a CF object whose one reference is handed to us.
    Some(unsafe { CFRetained::from_raw(pointer) })
}

fn app_element(pid: i32) -> Option<Element> {
    // SAFETY: no arguments; the result is owned by `owned`.
    let system = owned(unsafe { AXUIElementCreateSystemWide() }.cast())?;
    // SAFETY: a live element; on the system-wide one the timeout covers every element of this process.
    unsafe { AXUIElementSetMessagingTimeout(&system, TIMEOUT_SECS) };
    // SAFETY: any pid is accepted; the result is owned by `owned`.
    owned(unsafe { AXUIElementCreateApplication(pid) }.cast())
}

fn attribute(element: &CFType, name: &str) -> Option<Element> {
    let mut value = std::ptr::null();
    // SAFETY: `value` is a valid out pointer; on success it holds a reference we own.
    let status =
        unsafe { AXUIElementCopyAttributeValue(element, &CFString::from_str(name), &mut value) };
    if status != SUCCESS {
        return None;
    }
    owned(value)
}

fn text(element: &CFType, name: &str) -> Option<String> {
    let value = attribute(element, name)?.downcast::<CFString>().ok()?;
    Some(value.to_string())
}

fn elements(element: &CFType, name: &str) -> Vec<Element> {
    let Some(array) = attribute(element, name).and_then(|v| v.downcast::<CFArray>().ok()) else {
        return Vec::new();
    };
    (0..array.count())
        .filter_map(|index| {
            // SAFETY: `index` is below the count of this immutable array.
            let item = unsafe { array.value_at_index(index) };
            let item = NonNull::new(item.cast_mut().cast::<CFType>())?;
            // SAFETY: AX arrays hold CF objects; the array keeps this one alive while it is retained.
            Some(unsafe { CFRetained::retain(item) })
        })
        .collect()
}

fn says(element: &impl Node, is: impl Fn(&str) -> bool) -> bool {
    ["AXTitle", "AXValue", "AXDescription"]
        .iter()
        .any(|name| element.string(name).is_some_and(|t| is(&t)))
}

/// What one window or sheet holds of the dialog.
struct Container<N> {
    has_text: bool,
    allow: Option<N>,
    cancel: bool,
}

/// Searches one window or sheet; a window or sheet inside it is collected for its own search, so text and buttons must
/// belong to the same one. Web content is never entered.
fn search<N: Node>(
    element: &N,
    depth: usize,
    found: &mut Container<N>,
    nested: &mut Vec<(N, usize)>,
    skip: &impl Fn(&N) -> bool,
) {
    for child in element.children() {
        let role = child.string("AXRole").unwrap_or_default();
        match role.as_str() {
            "AXWebArea" => continue,
            "AXWindow" | "AXSheet" => {
                nested.push((child, depth + 1));
                continue;
            }
            "AXStaticText" | "AXHeading" => found.has_text |= says(&child, |t| t == DIALOG_TEXT),
            _ => {}
        }
        if depth + 1 < MAX_DEPTH {
            search(&child, depth + 1, found, nested, skip);
        }
        if role == "AXButton" {
            match child.string("AXTitle").as_deref() {
                Some(BUTTON_TITLE) if !skip(&child) => found.allow = Some(child),
                Some(CANCEL_TITLE) => found.cancel = true,
                _ => {}
            }
        }
    }
}

/// The `Allow` button of a dialog in one of `windows`, leaving out the buttons `skip` names.
fn allow_button<N: Node>(windows: Vec<N>, skip: &impl Fn(&N) -> bool) -> Option<N> {
    let mut containers: Vec<(N, usize)> = windows.into_iter().map(|w| (w, 0)).collect();
    while let Some((container, depth)) = containers.pop() {
        let mut found = Container {
            has_text: says(&container, |t| t == DIALOG_TEXT),
            allow: None,
            cancel: false,
        };
        search(&container, depth, &mut found, &mut containers, skip);
        if found.has_text && found.cancel && found.allow.is_some() {
            return found.allow;
        }
    }
    None
}

/// The `Allow` button in one of the listed windows, else in the focused one. The list leaves out the windows on another
/// Space until the switch there is over (some 400 ms after Chrome opened the dialog); the focused window is told at once.
fn listed_or_focused<N: Node + PartialEq>(
    listed: Vec<N>,
    focused: impl FnOnce() -> Option<N>,
    skip: &impl Fn(&N) -> bool,
) -> Option<N> {
    let focused = focused().filter(|window| !listed.contains(window));
    allow_button(listed, skip).or_else(|| allow_button(vec![focused?], skip))
}

/// Presses the element. True means the app took the action.
fn perform_press(element: &CFType) -> bool {
    // SAFETY: a live element and a constant action name.
    let status = unsafe { AXUIElementPerformAction(element, &CFString::from_str("AXPress")) };
    status == SUCCESS
}

/// The `Allow` button of an open remote debugging dialog. Equal when it is the same button.
#[derive(PartialEq)]
pub struct AllowDialog {
    button: Element,
}

impl AllowDialog {
    /// Presses `Allow`. True means Chrome took the action, not that the dialog closed.
    pub fn press(&self) -> bool {
        perform_press(&self.button)
    }

    /// Whether Accessibility says the button no longer exists. A dialog that is only out of sight still does.
    pub fn is_gone(&self) -> bool {
        let mut value = std::ptr::null();
        // SAFETY: `value` is a valid out pointer; on success it holds a reference we own.
        let status = unsafe {
            AXUIElementCopyAttributeValue(&self.button, &CFString::from_str("AXRole"), &mut value)
        };
        if status == SUCCESS {
            drop(owned(value));
        }
        status == INVALID_ELEMENT
    }
}

/// The dialog among the windows and sheets, or in the focused window, of the Chrome or web app shim with this pid: the
/// text `Allow remote debugging?` and the buttons titled exactly `Allow` and `Cancel`. The dialogs in `skip` are passed
/// over. `None` without the permission.
pub fn find_allow_dialog(pid: i32, skip: &[&AllowDialog]) -> Option<AllowDialog> {
    let app = app_element(pid)?;
    let skipped = |button: &Element| skip.iter().any(|d| d.button == *button);
    let focused = || attribute(&app, "AXFocusedWindow");
    listed_or_focused(elements(&app, "AXWindows"), focused, &skipped)
        .map(|button| AllowDialog { button })
}

/// What the walk from the infobar's text to its close button reads of an element.
trait Node: Sized {
    fn string(&self, name: &str) -> Option<String>;
    fn children(&self) -> Vec<Self>;
    fn parent(&self) -> Option<Self>;
}

impl Node for Element {
    fn string(&self, name: &str) -> Option<String> {
        text(self, name)
    }

    fn children(&self) -> Vec<Self> {
        elements(self, "AXChildren")
    }

    fn parent(&self) -> Option<Self> {
        attribute(self, "AXParent")
    }
}

fn is_close_button(element: &impl Node) -> bool {
    element.string("AXRole").is_some_and(|r| r == "AXButton")
        // Not a window's own close button.
        && element.string("AXSubrole").is_none_or(|r| r != "AXCloseButton")
        && ["AXTitle", "AXDescription"]
            .iter()
            .any(|name| element.string(name).is_some_and(|t| t == CLOSE_TITLE))
}

/// The `Close` button at most `levels` below `element`.
fn close_button_below<N: Node>(element: &N, levels: usize) -> Option<N> {
    for child in element.children() {
        if is_close_button(&child) {
            return Some(child);
        }
        if levels > 1
            && let Some(found) = close_button_below(&child, levels - 1)
        {
            return Some(found);
        }
    }
    None
}

/// The close button of the infobar holding `label`: looked for only inside the nearest alert dialog above the text, so
/// another infobar's button cannot be taken. A window is never searched.
fn infobar_close_button<N: Node>(label: &N) -> Option<N> {
    let mut element = label.parent()?;
    for _ in 0..INFOBAR_PARENTS {
        let role = element.string("AXRole").unwrap_or_default();
        if role == "AXWindow" || role == "AXApplication" {
            return None;
        }
        if element
            .string("AXSubrole")
            .is_some_and(|r| r == INFOBAR_SUBROLE)
        {
            return close_button_below(&element, CLOSE_DEPTH);
        }
        element = element.parent()?;
    }
    None
}

/// The static text of the infobar below `element`. Web content is never entered.
fn find_infobar_text(element: &CFType, depth: usize) -> Option<Element> {
    for child in elements(element, "AXChildren") {
        let role = text(&child, "AXRole").unwrap_or_default();
        if role == "AXWebArea" {
            continue;
        }
        if role == "AXStaticText"
            && says(&child, |t| t.strip_suffix('.').unwrap_or(t) == INFOBAR_TEXT)
        {
            return Some(child);
        }
        if depth + 1 < MAX_DEPTH
            && let Some(found) = find_infobar_text(&child, depth + 1)
        {
            return Some(found);
        }
    }
    None
}

/// The close (×) button of Chrome's automation infobar.
pub struct Infobar {
    close: Element,
}

impl Infobar {
    /// Presses the close button. True means Chrome took the action.
    pub fn close(&self) -> bool {
        perform_press(&self.close)
    }
}

/// The infobar with the text `Chrome is being controlled by automated test software` in a window of the first of these
/// processes (a Chrome and the shims of its web apps) that has one, and its close button. `None` without the permission.
pub fn find_automation_infobar(pids: &[i32]) -> Option<Infobar> {
    let mut no_close = false;
    let apps = pids.iter().filter_map(|&pid| app_element(pid));
    for window in apps.flat_map(|app| elements(&app, "AXWindows")) {
        let Some(label) = find_infobar_text(&window, 0) else {
            continue;
        };
        match infobar_close_button(&label) {
            Some(close) => {
                NO_CLOSE_REPORTED.store(false, Ordering::Relaxed);
                return Some(Infobar { close });
            }
            None => no_close = true,
        }
    }
    if !NO_CLOSE_REPORTED.swap(no_close, Ordering::Relaxed) && no_close {
        eprintln!("chrome infobar: the text is there but no close button was found");
    }
    None
}

/// Chrome announces the dialog as one in some runs and as the other in others.
const SHEET_NOTIFICATIONS: [&str; 2] = ["AXSheetCreated", "AXWindowCreated"];

/// Makes no AX call and reads nothing: it only calls the function `refcon` holds.
extern "C" fn on_notification(
    _observer: *const c_void,
    _element: *const c_void,
    _notification: *const c_void,
    refcon: *mut c_void,
) {
    // SAFETY: `refcon` is the `fn()` that `SheetWatch::new` registered.
    let on_sheet = unsafe { std::mem::transmute::<*mut c_void, fn()>(refcon) };
    on_sheet();
}

fn common_modes() -> Option<&'static CFRunLoopMode> {
    // SAFETY: a constant of the framework.
    unsafe { kCFRunLoopCommonModes }
}

/// An observer and its source on the main run loop.
struct Observed {
    /// Kept alive for its source.
    _observer: Element,
    source: CFRetained<CFRunLoopSource>,
}

// SAFETY: it only moves to the main thread, where the callback runs, to be taken down and released there; the thread
// that hands it over keeps no reference.
unsafe impl Send for Observed {}

impl Observed {
    fn remove(self) {
        if let Some(main) = CFRunLoop::main() {
            main.remove_source(Some(&self.source), common_modes());
        }
        self.source.invalidate();
    }
}

/// Watches one Chrome for new sheets and windows, until dropped.
pub struct SheetWatch(Option<Observed>);

impl SheetWatch {
    /// `on_sheet` runs on the main thread. `None` when AX refuses any part.
    pub fn new(pid: i32, on_sheet: fn()) -> Option<SheetWatch> {
        let app = app_element(pid)?;
        let mut observer = std::ptr::null();
        // SAFETY: `observer` is a valid out pointer; on success it holds a reference we own.
        let status = unsafe { AXObserverCreate(pid, on_notification, &mut observer) };
        if status != SUCCESS {
            return None;
        }
        let observer = owned(observer)?;
        for name in SHEET_NOTIFICATIONS {
            // SAFETY: a live observer and element; the refcon is a function pointer, valid for the whole process.
            let status = unsafe {
                AXObserverAddNotification(
                    &observer,
                    &app,
                    &CFString::from_str(name),
                    on_sheet as *mut c_void,
                )
            };
            if status != SUCCESS {
                return None;
            }
        }
        // SAFETY: a live observer; the source it returns is not owned by us.
        let source = NonNull::new(unsafe { AXObserverGetRunLoopSource(&observer) })?;
        // SAFETY: the observer keeps the source alive while it is retained.
        let source = unsafe { CFRetained::retain(source) };
        CFRunLoop::main()?.add_source(Some(&source), common_modes());
        Some(SheetWatch(Some(Observed {
            _observer: observer,
            source,
        })))
    }
}

impl Drop for SheetWatch {
    /// Taken down on the main queue, so never while the callback runs: the last references go there too.
    fn drop(&mut self) {
        if let Some(observed) = self.0.take() {
            dispatch2::DispatchQueue::main().exec_async(move || observed.remove());
        }
    }
}

/// Brings the application with this pid to the front. False when AX refuses or the app is gone.
pub fn set_frontmost(pid: i32) -> bool {
    let Some(app) = app_element(pid) else {
        return false;
    };
    let yes: &CFType = CFBoolean::new(true);
    // SAFETY: a live element, a constant attribute name and a boolean value.
    let status =
        unsafe { AXUIElementSetAttributeValue(&app, &CFString::from_str("AXFrontmost"), yes) };
    status == SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (parent, role, subrole, title or value). Row 0 is the window.
    type Row = (usize, &'static str, &'static str, &'static str);

    #[derive(Clone, Copy, PartialEq)]
    struct Fake<'a> {
        rows: &'a [Row],
        index: usize,
    }

    impl Node for Fake<'_> {
        fn string(&self, name: &str) -> Option<String> {
            let (_, role, subrole, label) = self.rows[self.index];
            let value = match name {
                "AXRole" => role,
                "AXSubrole" => subrole,
                _ => label,
            };
            (!value.is_empty()).then(|| value.to_string())
        }

        fn children(&self) -> Vec<Self> {
            (1..self.rows.len())
                .filter(|&index| self.rows[index].0 == self.index)
                .map(|index| Fake { index, ..*self })
                .collect()
        }

        fn parent(&self) -> Option<Self> {
            (self.index > 0).then(|| Fake {
                index: self.rows[self.index].0,
                ..*self
            })
        }
    }

    /// The tree of Chrome 159.
    const TREE: [Row; 12] = [
        (0, "AXWindow", "AXStandardWindow", ""),
        (0, "AXGroup", "AXApplicationGroup", "Infobar Container"),
        (1, "AXGroup", "AXApplicationAlertDialog", "Infobar"),
        (2, "AXGroup", "", ""),
        (2, "AXGroup", "", ""),
        (2, "AXGroup", "", ""),
        (5, "AXStaticText", "", INFOBAR_TEXT),
        (5, "AXButton", "", "Turn off in settings"),
        (2, "AXGroup", "", ""),
        (2, "AXGroup", "", ""),
        (9, "AXButton", "", CLOSE_TITLE),
        (1, "AXGroup", "", ""),
    ];
    const LABEL: usize = 6;
    const CLOSE: usize = 10;

    fn found(rows: &[Row]) -> Option<usize> {
        infobar_close_button(&Fake { rows, index: LABEL }).map(|button| button.index)
    }

    #[test]
    fn dialog_needs_the_text_allow_and_cancel() {
        let dialog = |rows: &[Row]| {
            let window = Fake { rows, index: 0 };
            allow_button(vec![window], &|_| false).map(|button| button.index)
        };
        let rows: [Row; 4] = [
            (0, "AXWindow", "", ""),
            (0, "AXHeading", "", DIALOG_TEXT),
            (0, "AXButton", "", BUTTON_TITLE),
            (0, "AXButton", "", CANCEL_TITLE),
        ];
        assert_eq!(dialog(&rows), Some(2));
        // A window whose title is the text, with a button of its own.
        assert_eq!(dialog(&rows[..3]), None);
        let window = Fake {
            rows: &rows,
            index: 0,
        };
        assert!(allow_button(vec![window], &|button| button.index == 2).is_none());
    }

    #[test]
    fn dialog_of_an_unlisted_focused_window_is_found() {
        let rows: [Row; 4] = [
            (0, "AXWindow", "", ""),
            (0, "AXHeading", "", DIALOG_TEXT),
            (0, "AXButton", "", BUTTON_TITLE),
            (0, "AXButton", "", CANCEL_TITLE),
        ];
        let window = Fake {
            rows: &rows,
            index: 0,
        };
        let find = |listed: Vec<Fake>, focused, skipped| {
            listed_or_focused(listed, || focused, &|b: &Fake| b.index == skipped).map(|b| b.index)
        };
        assert_eq!(find(vec![], Some(window), 0), Some(2));
        assert_eq!(find(vec![window], Some(window), 0), Some(2));
        assert_eq!(find(vec![window], None, 0), Some(2));
        assert_eq!(find(vec![], None, 0), None);
        // A refused dialog is not found again by the other way.
        assert_eq!(find(vec![], Some(window), 2), None);
    }

    #[test]
    fn close_button_of_the_real_tree() {
        assert_eq!(found(&TREE), Some(CLOSE));
    }

    #[test]
    fn close_button_of_another_infobar_is_not_taken() {
        let mut rows = TREE.to_vec();
        rows.push((1, "AXGroup", "AXApplicationAlertDialog", "Infobar"));
        rows.push((12, "AXButton", "", CLOSE_TITLE));
        assert_eq!(found(&rows), Some(CLOSE));
        rows[CLOSE].3 = "";
        assert_eq!(found(&rows), None);
    }

    #[test]
    fn dialog_without_close_and_text_outside_a_dialog() {
        let mut rows = TREE;
        rows[CLOSE].3 = "";
        assert_eq!(found(&rows), None);
        let mut rows = TREE;
        rows[2].2 = "";
        assert_eq!(found(&rows), None);
    }
}
