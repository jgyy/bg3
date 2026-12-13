//! The game's UI, through Noesis (the XAML UI library linked into the game).
//!
//! The bridge finds Noesis's functions by name in the executable's symbol table ([`crate::symbols`]) and puts itself in
//! front of `Noesis::View::Update` by replacing it in `Noesis::View`'s vtable (both its own slot and the one behind
//! the `IView` interface the game calls through). Each view update tells the bridge which views are alive, and runs
//! the bot's UI jobs ([`crate::jobs::UI`]) on the thread that owns the UI, right after the view's layout is fresh.
//!
//! A job can read every view's visual tree ([`dump`]: each element's class, name, text, place on screen and state)
//! and act on an element the way its own input would: click a button (`BaseButton::OnClick`), pick an item of a list
//! (`Selector::SetSelectedIndex`), move a slider (`RangeBase::SetValue`), type into a text box. Elements are named by
//! their address (`id`), and an action first checks that the element is still in a live view's tree.

pub mod data;
pub mod reflect;
pub mod text;

use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, CStr, CString};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::symbols;

/// The mangled names the bridge looks up.
mod names {
    /// `vtable for Noesis::View`
    pub const VIEW_VTABLE: &str = "_ZTVN6Noesis4ViewE";
    /// `Noesis::View::Update(double)`
    pub const VIEW_UPDATE: &str = "_ZN6Noesis4View6UpdateEd";
    /// its `IView` thunk
    pub const VIEW_UPDATE_THUNK: &str = "_ZThn16_N6Noesis4View6UpdateEd";
    /// `Noesis::View::GetContent() const`
    pub const VIEW_CONTENT: &str = "_ZNK6Noesis4View10GetContentEv";
    /// `Noesis::VisualTreeHelper::GetChildrenCount(Visual const*)`
    pub const CHILDREN_COUNT: &str = "_ZN6Noesis16VisualTreeHelper16GetChildrenCountEPKNS_6VisualE";
    /// `Noesis::VisualTreeHelper::GetChild(Visual const*, unsigned)`
    pub const CHILD: &str = "_ZN6Noesis16VisualTreeHelper8GetChildEPKNS_6VisualEj";
    /// `Noesis::VisualTreeHelper::GetRoot(Visual const*)`
    pub const ROOT: &str = "_ZN6Noesis16VisualTreeHelper7GetRootEPKNS_6VisualE";
    /// `Noesis::FrameworkElement::GetName() const`
    pub const NAME: &str = "_ZNK6Noesis16FrameworkElement7GetNameEv";
    /// `Noesis::TextBlock::GetText() const`
    pub const TEXT_BLOCK_TEXT: &str = "_ZNK6Noesis9TextBlock7GetTextEv";
    /// `Noesis::TextBox::GetText() const`
    pub const TEXT_BOX_TEXT: &str = "_ZNK6Noesis7TextBox7GetTextEv";
    /// `Noesis::TextBox::SetText(char const*)`
    pub const TEXT_BOX_SET_TEXT: &str = "_ZN6Noesis7TextBox7SetTextEPKc";
    /// `Noesis::UIElement::GetIsVisible() const`
    pub const IS_VISIBLE: &str = "_ZNK6Noesis9UIElement12GetIsVisibleEv";
    /// `Noesis::UIElement::GetIsEnabled() const`
    pub const IS_ENABLED: &str = "_ZNK6Noesis9UIElement12GetIsEnabledEv";
    /// `Noesis::UIElement::GetRenderSize() const` (answers a pointer to the size)
    pub const RENDER_SIZE: &str = "_ZNK6Noesis9UIElement13GetRenderSizeEv";
    /// `Noesis::Visual::PointToScreen(Point const&) const`
    pub const POINT_TO_SCREEN: &str = "_ZNK6Noesis6Visual13PointToScreenERKNS_5PointE";
    /// `Noesis::BaseButton::OnClick()`
    pub const BUTTON_CLICK: &str = "_ZN6Noesis10BaseButton7OnClickEv";
    /// `Noesis::ToggleButton::OnClick()`
    pub const TOGGLE_CLICK: &str = "_ZN6Noesis12ToggleButton7OnClickEv";
    /// `Noesis::ToggleButton::GetIsChecked() const` (answers a pointer to a `Nullable<bool>`)
    pub const IS_CHECKED: &str = "_ZNK6Noesis12ToggleButton12GetIsCheckedEv";
    /// `Noesis::Selector::GetSelectedIndex() const`
    pub const SELECTED_INDEX: &str = "_ZNK6Noesis8Selector16GetSelectedIndexEv";
    /// `Noesis::Selector::SetSelectedIndex(int)`
    pub const SET_SELECTED_INDEX: &str = "_ZN6Noesis8Selector16SetSelectedIndexEi";
    /// `Noesis::ItemsControl::GetItems() const`
    pub const ITEMS: &str = "_ZNK6Noesis12ItemsControl8GetItemsEv";
    /// `Noesis::ItemCollection::Count() const`
    pub const ITEMS_COUNT: &str = "_ZNK6Noesis14ItemCollection5CountEv";
    /// `Noesis::RangeBase::GetValue() const`
    pub const RANGE_VALUE: &str = "_ZNK6Noesis9RangeBase8GetValueEv";
    /// `Noesis::RangeBase::GetMinimum() const`
    pub const RANGE_MIN: &str = "_ZNK6Noesis9RangeBase10GetMinimumEv";
    /// `Noesis::RangeBase::GetMaximum() const`
    pub const RANGE_MAX: &str = "_ZNK6Noesis9RangeBase10GetMaximumEv";
    /// `Noesis::RangeBase::SetValue(float)`
    pub const SET_RANGE_VALUE: &str = "_ZN6Noesis9RangeBase8SetValueEf";
    /// `Noesis::Type::GetName() const`
    pub const TYPE_NAME: &str = "_ZNK6Noesis4Type7GetNameEv";
    /// `Noesis::TypeClass::GetBase() const`
    pub const TYPE_BASE: &str = "_ZNK6Noesis9TypeClass7GetBaseEv";
    /// `Noesis::UIElement::StaticGetClassType(TypeTag*)`
    pub const UI_ELEMENT: &str = "_ZN6Noesis9UIElement18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::FrameworkElement::StaticGetClassType(TypeTag*)`
    pub const FRAMEWORK_ELEMENT: &str = "_ZN6Noesis16FrameworkElement18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::TextBlock::StaticGetClassType(TypeTag*)`
    pub const TEXT_BLOCK: &str = "_ZN6Noesis9TextBlock18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::TextBox::StaticGetClassType(TypeTag*)`
    pub const TEXT_BOX: &str = "_ZN6Noesis7TextBox18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::BaseButton::StaticGetClassType(TypeTag*)`
    pub const BASE_BUTTON: &str = "_ZN6Noesis10BaseButton18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::ToggleButton::StaticGetClassType(TypeTag*)`
    pub const TOGGLE_BUTTON: &str = "_ZN6Noesis12ToggleButton18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::Selector::StaticGetClassType(TypeTag*)`
    pub const SELECTOR: &str = "_ZN6Noesis8Selector18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::RangeBase::StaticGetClassType(TypeTag*)`
    pub const RANGE_BASE: &str = "_ZN6Noesis9RangeBase18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::Run::StaticGetClassType(TypeTag*)`
    pub const RUN: &str = "_ZN6Noesis3Run18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::Span::StaticGetClassType(TypeTag*)`
    pub const SPAN: &str = "_ZN6Noesis4Span18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::Run::GetText() const`
    pub const RUN_TEXT: &str = "_ZNK6Noesis3Run7GetTextEv";
    /// `Noesis::TextBlock::GetInlines() const` (read for its field's offset only)
    pub const TEXT_BLOCK_INLINES: &str = "_ZNK6Noesis9TextBlock10GetInlinesEv";
    /// `Noesis::Span::GetInlines() const` (read for its field's offset only)
    pub const SPAN_INLINES: &str = "_ZNK6Noesis4Span10GetInlinesEv";
    /// `Noesis::BaseCollection::Count() const` (read for its field's offset only)
    pub const COLLECTION_COUNT: &str = "_ZNK6Noesis14BaseCollection5CountEv";
    /// `Noesis::BaseCollection::GetComponent(unsigned) const` (read for its field's offset only)
    pub const COLLECTION_GET: &str = "_ZNK6Noesis14BaseCollection12GetComponentEj";
    /// `Noesis::MenuItem::StaticGetClassType(TypeTag*)`
    pub const MENU_ITEM: &str = "_ZN6Noesis8MenuItem18StaticGetClassTypeEPNS_7TypeTagIS0_EE";
    /// `Noesis::MenuItem::OnItemClicked()`
    pub const MENU_ITEM_CLICK: &str = "_ZN6Noesis8MenuItem13OnItemClickedEv";

    /// Every name above.
    pub const ALL: [&str; 45] = [
        VIEW_VTABLE,
        VIEW_UPDATE,
        VIEW_UPDATE_THUNK,
        VIEW_CONTENT,
        CHILDREN_COUNT,
        CHILD,
        ROOT,
        NAME,
        TEXT_BLOCK_TEXT,
        TEXT_BOX_TEXT,
        TEXT_BOX_SET_TEXT,
        IS_VISIBLE,
        IS_ENABLED,
        RENDER_SIZE,
        POINT_TO_SCREEN,
        BUTTON_CLICK,
        TOGGLE_CLICK,
        IS_CHECKED,
        SELECTED_INDEX,
        SET_SELECTED_INDEX,
        ITEMS,
        ITEMS_COUNT,
        RANGE_VALUE,
        RANGE_MIN,
        RANGE_MAX,
        SET_RANGE_VALUE,
        TYPE_NAME,
        TYPE_BASE,
        UI_ELEMENT,
        FRAMEWORK_ELEMENT,
        TEXT_BLOCK,
        TEXT_BOX,
        BASE_BUTTON,
        TOGGLE_BUTTON,
        SELECTOR,
        RANGE_BASE,
        RUN,
        SPAN,
        RUN_TEXT,
        TEXT_BLOCK_INLINES,
        SPAN_INLINES,
        COLLECTION_COUNT,
        COLLECTION_GET,
        MENU_ITEM,
        MENU_ITEM_CLICK,
    ];
}

/// The classes the bridge checks before calling a class's functions (their `TypeClass`es).
#[derive(Debug, Clone, Copy)]
struct Classes {
    /// `Noesis::UIElement`
    ui_element: usize,
    /// `Noesis::FrameworkElement`
    framework_element: usize,
    /// `Noesis::TextBlock`
    text_block: usize,
    /// `Noesis::TextBox`
    text_box: usize,
    /// `Noesis::BaseButton`
    base_button: usize,
    /// `Noesis::ToggleButton`
    toggle_button: usize,
    /// `Noesis::Selector`
    selector: usize,
    /// `Noesis::RangeBase`
    range_base: usize,
    /// `Noesis::Run`
    run: usize,
    /// `Noesis::Span`
    span: usize,
    /// `Noesis::MenuItem`
    menu_item: usize,
}

/// A point, as Noesis passes it (two floats, in a vector register when returned).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct Point {
    /// x
    x: f32,
    /// y
    y: f32,
}

/// A size, as Noesis stores it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct Size {
    /// width
    w: f32,
    /// height
    h: f32,
}

/// Noesis's functions, found in the executable.
struct Fns {
    /// `View::GetContent`
    view_content: unsafe extern "C" fn(usize) -> usize,
    /// `VisualTreeHelper::GetChildrenCount`
    children_count: unsafe extern "C" fn(usize) -> u32,
    /// `VisualTreeHelper::GetChild`
    child: unsafe extern "C" fn(usize, u32) -> usize,
    /// `VisualTreeHelper::GetRoot`
    root: unsafe extern "C" fn(usize) -> usize,
    /// `FrameworkElement::GetName`
    name: unsafe extern "C" fn(usize) -> *const c_char,
    /// `TextBlock::GetText`
    text_block_text: unsafe extern "C" fn(usize) -> *const c_char,
    /// `TextBox::GetText`
    text_box_text: unsafe extern "C" fn(usize) -> *const c_char,
    /// `TextBox::SetText`
    text_box_set_text: unsafe extern "C" fn(usize, *const c_char),
    /// `UIElement::GetIsVisible`
    is_visible: unsafe extern "C" fn(usize) -> bool,
    /// `UIElement::GetIsEnabled`
    is_enabled: unsafe extern "C" fn(usize) -> bool,
    /// `UIElement::GetRenderSize`
    render_size: unsafe extern "C" fn(usize) -> *const Size,
    /// `Visual::PointToScreen`
    point_to_screen: unsafe extern "C" fn(usize, *const Point) -> Point,
    /// `BaseButton::OnClick`
    button_click: unsafe extern "C" fn(usize),
    /// `ToggleButton::OnClick`
    toggle_click: unsafe extern "C" fn(usize),
    /// `ToggleButton::GetIsChecked`
    is_checked: unsafe extern "C" fn(usize) -> *const u8,
    /// `Selector::GetSelectedIndex`
    selected_index: unsafe extern "C" fn(usize) -> i32,
    /// `Selector::SetSelectedIndex`
    set_selected_index: unsafe extern "C" fn(usize, i32),
    /// `ItemsControl::GetItems`
    items: unsafe extern "C" fn(usize) -> usize,
    /// `ItemCollection::Count`
    items_count: unsafe extern "C" fn(usize) -> i32,
    /// `RangeBase::GetValue`
    range_value: unsafe extern "C" fn(usize) -> f32,
    /// `RangeBase::GetMinimum`
    range_min: unsafe extern "C" fn(usize) -> f32,
    /// `RangeBase::GetMaximum`
    range_max: unsafe extern "C" fn(usize) -> f32,
    /// `RangeBase::SetValue`
    set_range_value: unsafe extern "C" fn(usize, f32),
    /// the reflection functions
    reflect: reflect::Reflect,
    /// `Run::GetText`
    run_text: unsafe extern "C" fn(usize) -> *const c_char,
    /// where inline text lives (None when the accessors' code was not as expected: inline text then reads empty)
    text_layout: Option<text::Layout>,
    /// each checked class's `StaticGetClassType`, in [`Classes`]' order
    static_classes: [usize; 11],
    /// `MenuItem::OnItemClicked`
    menu_item_click: unsafe extern "C" fn(usize),
    /// the classes checked against, found on the UI thread on first use (Noesis registers types lazily, and its
    /// type registry must not be touched from another thread)
    classes: OnceLock<Classes>,
}

impl Fns {
    /// The classes checked against (only ever called on the UI thread).
    fn classes(&self) -> &Classes {
        self.classes.get_or_init(|| {
            let c = self.static_classes;
            // SAFETY: each address is a StaticGetClassType, called on the UI thread after the UI is running.
            unsafe {
                Classes {
                    ui_element: static_class(c[0]),
                    framework_element: static_class(c[1]),
                    text_block: static_class(c[2]),
                    text_box: static_class(c[3]),
                    base_button: static_class(c[4]),
                    toggle_button: static_class(c[5]),
                    selector: static_class(c[6]),
                    range_base: static_class(c[7]),
                    run: static_class(c[8]),
                    span: static_class(c[9]),
                    menu_item: static_class(c[10]),
                }
            }
        })
    }
}

/// The functions, once found (None when a name is missing: the UI is then unavailable).
static FNS: OnceLock<Option<Fns>> = OnceLock::new();
/// The original `View::Update` (0 until hooked).
static ORIG_UPDATE: AtomicUsize = AtomicUsize::new(0);
/// The original `IView::Update` thunk (0 until hooked).
static ORIG_UPDATE_THUNK: AtomicUsize = AtomicUsize::new(0);
/// Views and when each last updated (milliseconds of real time: the UI's thread reads a clock that may run fast).
static VIEWS: Mutex<Option<HashMap<usize, u64>>> = Mutex::new(None);
/// How recently (in milliseconds) a view must have updated to count as alive.
const ALIVE: u64 = 1500;

/// Finds Noesis's functions and hooks `View::Update` (once; slow: it reads the executable's symbol table).
pub fn install() {
    let fns = FNS.get_or_init(|| match lookup_all() {
        Ok((fns, vtable, update, thunk)) => {
            hook_vtable(vtable, update, thunk);
            Some(fns)
        }
        Err(e) => {
            crate::log!("ui: unavailable: {e}");
            None
        }
    });
    if fns.is_some() {
        crate::log!("ui: Noesis found");
    }
}

/// Looks every function up; answers them with the View vtable, `Update` and its thunk.
fn lookup_all() -> Result<(Fns, symbols::Symbol, usize, usize), String> {
    let syms = symbols::lookup(&names::ALL).map_err(|e| format!("cannot read the executable's symbols: {e}"))?;
    let missing: Vec<&str> = names::ALL.iter().copied().filter(|n| !syms.contains_key(*n)).collect();
    if !missing.is_empty() {
        return Err(format!("missing symbols: {missing:?}"));
    }
    let a = |n: &str| syms.get(n).map(|s| s.addr).unwrap_or(0);
    // SAFETY: every address is the named function, whose signature each field's type spells out.
    let fns = unsafe {
        Fns {
            view_content: fp(a(names::VIEW_CONTENT)),
            children_count: fp(a(names::CHILDREN_COUNT)),
            child: fp(a(names::CHILD)),
            root: fp(a(names::ROOT)),
            name: fp(a(names::NAME)),
            text_block_text: fp(a(names::TEXT_BLOCK_TEXT)),
            text_box_text: fp(a(names::TEXT_BOX_TEXT)),
            text_box_set_text: fp(a(names::TEXT_BOX_SET_TEXT)),
            is_visible: fp(a(names::IS_VISIBLE)),
            is_enabled: fp(a(names::IS_ENABLED)),
            render_size: fp(a(names::RENDER_SIZE)),
            point_to_screen: fp(a(names::POINT_TO_SCREEN)),
            button_click: fp(a(names::BUTTON_CLICK)),
            toggle_click: fp(a(names::TOGGLE_CLICK)),
            is_checked: fp(a(names::IS_CHECKED)),
            selected_index: fp(a(names::SELECTED_INDEX)),
            set_selected_index: fp(a(names::SET_SELECTED_INDEX)),
            items: fp(a(names::ITEMS)),
            items_count: fp(a(names::ITEMS_COUNT)),
            range_value: fp(a(names::RANGE_VALUE)),
            range_min: fp(a(names::RANGE_MIN)),
            range_max: fp(a(names::RANGE_MAX)),
            set_range_value: fp(a(names::SET_RANGE_VALUE)),
            reflect: reflect::Reflect { name: fp(a(names::TYPE_NAME)), base: fp(a(names::TYPE_BASE)) },
            static_classes: [
                a(names::UI_ELEMENT),
                a(names::FRAMEWORK_ELEMENT),
                a(names::TEXT_BLOCK),
                a(names::TEXT_BOX),
                a(names::BASE_BUTTON),
                a(names::TOGGLE_BUTTON),
                a(names::SELECTOR),
                a(names::RANGE_BASE),
                a(names::RUN),
                a(names::SPAN),
                a(names::MENU_ITEM),
            ],
            menu_item_click: fp(a(names::MENU_ITEM_CLICK)),
            run_text: fp(a(names::RUN_TEXT)),
            text_layout: text::layout(a(names::TEXT_BLOCK_INLINES), a(names::SPAN_INLINES), a(names::COLLECTION_COUNT), a(names::COLLECTION_GET)),
            classes: OnceLock::new(),
        }
    };
    let vtable = syms.get(names::VIEW_VTABLE).copied().ok_or("no View vtable")?;
    Ok((fns, vtable, a(names::VIEW_UPDATE), a(names::VIEW_UPDATE_THUNK)))
}

/// A class's `TypeClass`, from its `StaticGetClassType(TypeTag*)` at `addr` (the tag is not read).
///
/// # Safety
/// `addr` must be a `StaticGetClassType` function.
unsafe fn static_class(addr: usize) -> usize {
    let f: unsafe extern "C" fn(usize) -> usize = fp(addr);
    f(0)
}

/// A function pointer of type `F` from an address.
///
/// # Safety
/// `addr` must be a function of exactly the signature `F` spells (`F` a function pointer type).
unsafe fn fp<F: Copy>(addr: usize) -> F {
    debug_assert_eq!(std::mem::size_of::<F>(), std::mem::size_of::<usize>());
    std::mem::transmute_copy::<usize, F>(&addr)
}

/// The most of a vtable that is looked through, in bytes (a Mach-O symbol's size is the distance to the next
/// symbol, which for the last of a section is none).
const VTABLE_MOST: usize = 4096;

/// Replaces `Update` and its thunk in the View vtable with the bridge's hooks.
fn hook_vtable(vtable: symbols::Symbol, update: usize, thunk: usize) {
    let mut hooked = 0;
    for slot in (vtable.addr..vtable.addr + vtable.size.min(VTABLE_MOST)).step_by(8) {
        // SAFETY: the slot lies inside the vtable the symbol table describes.
        let current = unsafe { *(slot as *const usize) };
        let (replacement, orig) = if current == update {
            (hook_update as *const () as usize, &ORIG_UPDATE)
        } else if current == thunk {
            (hook_update_thunk as *const () as usize, &ORIG_UPDATE_THUNK)
        } else {
            continue;
        };
        orig.store(current, Ordering::Release);
        if write_protected(slot, replacement) {
            hooked += 1;
        }
    }
    crate::log!("ui: {hooked} View::Update slots hooked");
}

/// Writes `value` into the read-only word at `addr` (made writable for the moment).
#[cfg(target_os = "linux")]
fn write_protected(addr: usize, value: usize) -> bool {
    // SAFETY: sysconf has no preconditions.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize;
    let start = addr & !(page - 1);
    // SAFETY: the page holds the vtable; it is made writable, one aligned word written, and made read-only again.
    unsafe {
        if libc::mprotect(start as *mut std::ffi::c_void, page, libc::PROT_READ | libc::PROT_WRITE) != 0 {
            crate::log!("ui: mprotect failed at {addr:#x}");
            return false;
        }
        std::ptr::write_volatile(addr as *mut usize, value);
        libc::mprotect(start as *mut std::ffi::c_void, page, libc::PROT_READ);
    }
    true
}

/// Writes `value` into the read-only word at `addr` (its page made the process's own and writable).
#[cfg(target_os = "macos")]
fn write_protected(addr: usize, value: usize) -> bool {
    symbols::write_word(addr, value)
}

/// Hook: `View::Update(double)` (called on a `View*`).
unsafe extern "C" fn hook_update(view: usize, time: f64) -> u64 {
    let f: unsafe extern "C" fn(usize, f64) -> u64 = std::mem::transmute(ORIG_UPDATE.load(Ordering::Acquire));
    let r = f(view, time);
    after_update(view);
    r
}

/// Hook: the `IView::Update(double)` thunk (called on the `IView` inside a `View`, 16 bytes in).
unsafe extern "C" fn hook_update_thunk(iview: usize, time: f64) -> u64 {
    let f: unsafe extern "C" fn(usize, f64) -> u64 = std::mem::transmute(ORIG_UPDATE_THUNK.load(Ordering::Acquire));
    let r = f(iview, time);
    after_update(iview - 16);
    r
}

thread_local! {
    /// The view whose update the UI thread is in (0 outside one): the only view a UI job may touch, since another
    /// view the bridge saw lately may have been destroyed since.
    static CURRENT_VIEW: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Notes the view as seen and runs the bot's UI jobs, which may read and act on this view only.
fn after_update(view: usize) {
    if let Ok(mut views) = VIEWS.lock() {
        views.get_or_insert_with(HashMap::new).insert(view, crate::speed::real_ms());
    }
    CURRENT_VIEW.with(|c| c.set(view));
    crate::jobs::UI.run_all();
    CURRENT_VIEW.with(|c| c.set(0));
}

/// The view a UI job may use: the one being updated now (none outside a view's update).
fn live_views() -> Vec<usize> {
    let v = CURRENT_VIEW.with(|c| c.get());
    if v == 0 {
        Vec::new()
    } else {
        vec![v]
    }
}

/// How many views updated lately (for the status only: these addresses are never followed).
fn recent_views() -> usize {
    let Ok(mut guard) = VIEWS.lock() else { return 0 };
    let views = guard.get_or_insert_with(HashMap::new);
    let now = crate::speed::real_ms();
    views.retain(|_, updated| now.saturating_sub(*updated) < ALIVE);
    views.len()
}

/// The functions, if found.
fn fns() -> Result<&'static Fns, String> {
    FNS.get().and_then(Option::as_ref).ok_or_else(|| "the UI is not available (Noesis not found yet)".to_string())
}

/// A C string as a Rust string (empty for null).
///
/// # Safety
/// `p` must be null or a valid C string.
unsafe fn string(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

/// One element, read.
struct Element<'a> {
    /// the functions
    f: &'a Fns,
    /// its address
    at: usize,
    /// its class (`TypeClass`)
    class: usize,
}

impl<'a> Element<'a> {
    /// The element at `at`.
    ///
    /// # Safety
    /// `at` must be a live Noesis visual.
    unsafe fn new(f: &'a Fns, at: usize) -> Self {
        Element { f, at, class: reflect::class_of(at) }
    }
    /// Whether its class is or derives from `class`.
    fn is(&self, class: usize) -> bool {
        // SAFETY: both are TypeClasses.
        unsafe { reflect::derives(self.f.reflect, self.class, class) }
    }
    /// Its class's name.
    fn class_name(&self) -> String {
        // SAFETY: the element's own TypeClass.
        unsafe { reflect::name(self.f.reflect, self.class) }
    }
    /// Its children in the visual tree.
    fn children(&self) -> Vec<usize> {
        // SAFETY: the element is a live visual.
        unsafe {
            let n = (self.f.children_count)(self.at).min(4096);
            (0..n).map(|i| (self.f.child)(self.at, i)).filter(|&c| c != 0).collect()
        }
    }
    /// Whether it is shown.
    fn visible(&self) -> bool {
        // SAFETY: checked to be a UIElement first.
        self.is(self.f.classes().ui_element) && unsafe { (self.f.is_visible)(self.at) }
    }
    /// Its rectangle on screen: x, y, width, height.
    fn rect(&self) -> Option<[f32; 4]> {
        if !self.is(self.f.classes().ui_element) {
            return None;
        }
        // SAFETY: a UIElement; the size pointer points into the element.
        unsafe {
            let size = *(self.f.render_size)(self.at);
            let origin = (self.f.point_to_screen)(self.at, &Point::default());
            let corner = (self.f.point_to_screen)(self.at, &Point { x: size.w, y: size.h });
            Some([origin.x, origin.y, corner.x - origin.x, corner.y - origin.y])
        }
    }
    /// The text of the inlines held at `owner + field` (runs, and spans of runs), `depth` spans deep.
    fn inline_text(&self, owner: usize, field: usize, depth: u32) -> String {
        let Some(layout) = self.f.text_layout else { return String::new() };
        if depth > 8 {
            return String::new();
        }
        let classes = self.f.classes();
        let mut out = String::new();
        // SAFETY: `owner` is a live TextBlock or Span; its inlines are live Noesis objects.
        unsafe {
            for item in text::inlines(owner, field, &layout) {
                let class = reflect::class_of(item);
                if reflect::derives(self.f.reflect, class, classes.run) {
                    out.push_str(&string((self.f.run_text)(item)));
                } else if reflect::derives(self.f.reflect, class, classes.span) {
                    out.push_str(&self.inline_text(item, layout.span_inlines, depth + 1));
                } else {
                    out.push(' ');
                }
            }
        }
        out
    }

    /// Its own text (a TextBlock's or TextBox's, a TextBlock's inlines when its `Text` is empty), if any.
    fn text(&self) -> Option<String> {
        // SAFETY: each getter is called only on its own class.
        unsafe {
            if self.is(self.f.classes().text_block) {
                let t = string((self.f.text_block_text)(self.at));
                if !t.is_empty() {
                    return Some(t);
                }
                let field = self.f.text_layout.map(|l| l.text_block_inlines).unwrap_or(0);
                Some(if field == 0 { t } else { self.inline_text(self.at, field, 0).trim().to_string() })
            } else if self.is(self.f.classes().text_box) {
                Some(string((self.f.text_box_text)(self.at)))
            } else {
                None
            }
        }
    }
    /// Whether it is something the bot can act on.
    fn interactive(&self) -> bool {
        let c = self.f.classes();
        self.is(c.base_button) || self.is(c.selector) || self.is(c.range_base) || self.is(c.text_box) || self.is(c.menu_item)
    }
    /// What it shows and its state, without its children.
    fn info(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("id".into(), Value::from(self.at as u64));
        m.insert("type".into(), Value::from(self.class_name()));
        // SAFETY: each getter is called only on its own class.
        unsafe {
            if self.is(self.f.classes().framework_element) {
                let name = string((self.f.name)(self.at));
                if !name.is_empty() {
                    m.insert("name".into(), Value::from(name));
                }
            }
            if let Some(t) = self.text() {
                m.insert("text".into(), Value::from(t));
            }
            if let Some(r) = self.rect() {
                m.insert("rect".into(), json!([r[0].round(), r[1].round(), r[2].round(), r[3].round()]));
            }
            if self.interactive() {
                m.insert("enabled".into(), Value::from((self.f.is_enabled)(self.at)));
            }
            if self.is(self.f.classes().toggle_button) {
                let p = (self.f.is_checked)(self.at);
                if !p.is_null() {
                    m.insert("checked_raw".into(), json!([*p, *p.add(1)]));
                }
            }
            if self.is(self.f.classes().selector) {
                m.insert("selected".into(), Value::from((self.f.selected_index)(self.at)));
                let items = (self.f.items)(self.at);
                if items != 0 {
                    m.insert("count".into(), Value::from((self.f.items_count)(items)));
                }
            }
            if self.is(self.f.classes().range_base) {
                m.insert("value".into(), Value::from((self.f.range_value)(self.at)));
                m.insert("min".into(), Value::from((self.f.range_min)(self.at)));
                m.insert("max".into(), Value::from((self.f.range_max)(self.at)));
            }
        }
        m
    }
}

/// How to read the tree.
#[derive(Debug, Clone, Deserialize)]
pub struct DumpOptions {
    /// keep hidden elements too
    #[serde(default)]
    pub hidden: bool,
    /// keep every element, not only those with a name, text, something to act on, or such children
    #[serde(default)]
    pub all: bool,
    /// how deep to go
    #[serde(default)]
    pub max_depth: Option<u32>,
}

/// One element and what is kept below it.
fn node(f: &Fns, at: usize, depth: u32, opts: &DumpOptions, budget: &mut usize) -> Option<Value> {
    if *budget == 0 {
        return None;
    }
    *budget -= 1;
    // SAFETY: `at` came from the live visual tree.
    let e = unsafe { Element::new(f, at) };
    if !opts.hidden && e.is(f.classes().ui_element) && !e.visible() {
        return None;
    }
    let mut info = e.info();
    let deeper = opts.max_depth.is_none_or(|d| depth < d);
    let kids: Vec<Value> = if deeper { e.children().into_iter().filter_map(|c| node(f, c, depth + 1, opts, budget)).collect() } else { Vec::new() };
    let notable = info.contains_key("name") || info.get("text").and_then(Value::as_str).is_some_and(|t| !t.is_empty()) || e.interactive();
    if !opts.all && !notable {
        match kids.len() {
            0 => return None,
            1 => return kids.into_iter().next(),
            _ => {}
        }
    }
    if !kids.is_empty() {
        info.insert("children".into(), Value::from(kids));
    }
    Some(Value::Object(info))
}

/// Every live view's tree (runs on the UI thread).
pub fn dump(opts: &DumpOptions) -> Result<Value, String> {
    let f = fns()?;
    let mut out = Vec::new();
    let mut budget = 50_000usize;
    for view in live_views() {
        // SAFETY: the view updated within the last moments, on this thread.
        let content = unsafe { (f.view_content)(view) };
        if content == 0 {
            continue;
        }
        // SAFETY: the content is a live visual; its root holds the popups too.
        let root = unsafe { (f.root)(content) };
        let top = if root != 0 { root } else { content };
        if let Some(tree) = node(f, top, 0, opts, &mut budget) {
            out.push(json!({ "view": view as u64, "tree": tree }));
        }
    }
    Ok(Value::from(out))
}

/// Every element (visible ones only unless `hidden`) of the live views, with its parent.
fn walk_all(f: &Fns, hidden: bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for view in live_views() {
        // SAFETY: as in `dump`.
        let content = unsafe { (f.view_content)(view) };
        if content == 0 {
            continue;
        }
        // SAFETY: as in `dump`.
        let root = unsafe { (f.root)(content) };
        let mut stack = vec![(if root != 0 { root } else { content }, 0usize)];
        while let Some((at, parent)) = stack.pop() {
            if out.len() > 200_000 {
                break;
            }
            // SAFETY: from the live tree.
            let e = unsafe { Element::new(f, at) };
            if !hidden && e.is(f.classes().ui_element) && !e.visible() {
                continue;
            }
            out.push((at, parent));
            stack.extend(e.children().into_iter().map(|c| (c, at)));
        }
    }
    out
}

/// Elements whose text is `text` (or contains it, unless `exact`), shown ones only: each with the nearest button
/// around it.
pub fn find(text: &str, exact: bool) -> Result<Value, String> {
    let f = fns()?;
    let all = walk_all(f, false);
    let parents: HashMap<usize, usize> = all.iter().copied().collect();
    let mut hits = Vec::new();
    for &(at, _) in &all {
        // SAFETY: from the live tree.
        let e = unsafe { Element::new(f, at) };
        let Some(t) = e.text() else { continue };
        if (exact && t == text) || (!exact && t.contains(text)) {
            let mut m = e.info();
            if let Some(b) = button_around(f, at, &parents) {
                // SAFETY: from the live tree.
                m.insert("button".into(), Value::Object(unsafe { Element::new(f, b) }.info()));
            }
            hits.push(Value::Object(m));
        }
    }
    Ok(Value::from(hits))
}

/// The nearest button at or above `at` (at most 12 levels up).
fn button_around(f: &Fns, mut at: usize, parents: &HashMap<usize, usize>) -> Option<usize> {
    for _ in 0..12 {
        // SAFETY: from the live tree.
        if unsafe { Element::new(f, at) }.is(f.classes().base_button) {
            return Some(at);
        }
        at = *parents.get(&at).filter(|&&p| p != 0)?;
    }
    None
}

/// What the bot asks the UI to do.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// click the button `id`
    Click {
        /// the button
        id: u64,
    },
    /// click the button around the shown text `text` (exactly that text, the first one found)
    ClickText {
        /// the text
        text: String,
    },
    /// pick item `index` of the list `id`
    Select {
        /// the list
        id: u64,
        /// the item
        index: i32,
    },
    /// set the slider `id` to `value`
    SetValue {
        /// the slider
        id: u64,
        /// the value
        value: f32,
    },
    /// set the text box `id`'s text
    SetText {
        /// the text box
        id: u64,
        /// the text
        text: String,
    },
}

/// Does `action` (runs on the UI thread); answers the element acted on.
pub fn act(action: &Action) -> Result<Value, String> {
    let f = fns()?;
    let all: HashSet<usize> = walk_all(f, false).into_iter().map(|(a, _)| a).collect();
    let live = |id: u64| -> Result<Element<'_>, String> {
        let at = id as usize;
        if !all.contains(&at) {
            return Err(format!("element {id} is not shown now"));
        }
        // SAFETY: the element is in a live view's tree.
        Ok(unsafe { Element::new(f, at) })
    };
    let e = match action {
        Action::Click { id } => click(live(*id)?)?,
        Action::ClickText { text } => {
            let found = find(text, true)?;
            let id =
                found.as_array().and_then(|hits| hits.iter().find_map(|h| h.get("button").and_then(|b| b.get("id")).and_then(Value::as_u64))).ok_or_else(|| format!("no button shows {text:?}"))?;
            click(live(id)?)?
        }
        Action::Select { id, index } => {
            let e = live(*id)?;
            if !e.is(f.classes().selector) {
                return Err(format!("{} is not a list", e.class_name()));
            }
            // SAFETY: a Selector.
            unsafe { (f.set_selected_index)(e.at, *index) };
            e
        }
        Action::SetValue { id, value } => {
            let e = live(*id)?;
            if !e.is(f.classes().range_base) {
                return Err(format!("{} is not a slider", e.class_name()));
            }
            // SAFETY: a RangeBase.
            unsafe { (f.set_range_value)(e.at, *value) };
            e
        }
        Action::SetText { id, text } => {
            let e = live(*id)?;
            if !e.is(f.classes().text_box) {
                return Err(format!("{} is not a text box", e.class_name()));
            }
            let c = CString::new(text.as_str()).map_err(|_| "the text has a NUL byte".to_string())?;
            // SAFETY: a TextBox; Noesis copies the text.
            unsafe { (f.text_box_set_text)(e.at, c.as_ptr()) };
            e
        }
    };
    Ok(Value::Object(e.info()))
}

/// Clicks a button (or a menu item) the way its own input does.
fn click(e: Element<'_>) -> Result<Element<'_>, String> {
    if e.is(e.f.classes().menu_item) {
        // SAFETY: a MenuItem.
        unsafe { (e.f.menu_item_click)(e.at) };
    } else if e.is(e.f.classes().toggle_button) {
        // SAFETY: a ToggleButton.
        unsafe { (e.f.toggle_click)(e.at) };
    } else if e.is(e.f.classes().base_button) {
        // SAFETY: a BaseButton.
        unsafe { (e.f.button_click)(e.at) };
    } else {
        return Err(format!("{} is not a button", e.class_name()));
    }
    Ok(e)
}

/// Whether the UI hooks are in place, and how many views are alive.
pub fn status() -> Value {
    json!({
        "available": FNS.get().is_some_and(Option::is_some),
        "hooked": ORIG_UPDATE.load(Ordering::Relaxed) != 0 || ORIG_UPDATE_THUNK.load(Ordering::Relaxed) != 0,
        "views": recent_views(),
        "frames": crate::jobs::UI.runs(),
    })
}
