#[cfg(target_os = "macos")]
pub fn configure(window: &mut gpui_kit::Window) -> Result<(), String> {
    use cocoa::{
        appkit::{NSWindow, NSWindowButton},
        base::{YES, id, nil},
    };
    use objc::{msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).map_err(|e| e.to_string())?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err("Expected AppKit window".into());
    };
    // GPUI invokes this during window creation on the main thread. The borrowed
    // AppKit handle names its live NSView; no native pointer is retained.
    unsafe {
        let view = handle.ns_view.as_ptr() as id;
        let native_window: id = msg_send![view, window];
        if native_window == nil {
            return Err("GPUI view has no NSWindow".into());
        }
        for button in [
            NSWindowButton::NSWindowCloseButton,
            NSWindowButton::NSWindowMiniaturizeButton,
            NSWindowButton::NSWindowZoomButton,
        ] {
            let control = native_window.standardWindowButton_(button);
            if control != nil {
                let _: () = msg_send![control, setHidden: YES];
            }
        }
        tint_background(native_window);
    }
    Ok(())
}

/// The glass tint of the macOS window behind its transparent background.
#[cfg(target_os = "macos")]
unsafe fn tint_background(native_window: cocoa::base::id) {
    use cocoa::{
        appkit::{NSColor, NSWindow},
        base::nil,
    };
    unsafe {
        native_window.setBackgroundColor_(NSColor::colorWithRed_green_blue_alpha_(
            nil,
            50. / 255.,
            158. / 255.,
            163.5 / 255.,
            0.45,
        ));
    }
}
/// Windows: the window's corners are the app's to draw (see [`corner`]), so the system's own
/// rounding and its 1px border are switched off. Windows 11 would otherwise clip and outline
/// the frameless window at its own, smaller radius on top of the app's, and with the rounding
/// off it still outlines the window's square bounds, which shows as a square edge around the
/// app's rounded corners. Windows 10 has neither setting; the calls fail there and that is
/// fine.
#[cfg(target_os = "windows")]
pub fn configure(window: &mut gpui_kit::Window) -> Result<(), String> {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    // DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_DONOTROUND = 1.
    const WINDOW_CORNER_PREFERENCE: u32 = 33;
    let Ok(hwnd) = native_window(window) else {
        return Ok(());
    };
    // DWMWA_BORDER_COLOR = 34, DWMWA_COLOR_NONE = 0xFFFFFFFE.
    const BORDER_COLOR: u32 = 34;
    let preference: i32 = 1;
    let no_border: u32 = 0xFFFF_FFFE;
    // SAFETY: `hwnd` is the live window of this GPUI window; the values outlive the calls and
    // the size passed is their own.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            WINDOW_CORNER_PREFERENCE,
            std::ptr::from_ref(&preference).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        DwmSetWindowAttribute(
            hwnd,
            BORDER_COLOR,
            std::ptr::from_ref(&no_border).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
    Ok(())
}
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn configure(_: &mut gpui_kit::Window) -> Result<(), String> {
    Ok(())
}

/// The radius the main window's corners are drawn with. On macOS the system clips the window
/// to its own corners and the app's content follows them; on Windows and Linux the window is
/// frameless and transparent, so the app draws the same corners itself, and the surfaces that
/// reach them (atmosphere, rail, full player) all take this value.
pub const WINDOW_CORNER: f32 = 20.;

static CORNER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The corner radius to paint with right now: [`WINDOW_CORNER`], or none where the window
/// fills the screen and a transparent notch would show the desktop through it. macOS keeps its
/// corners when zoomed, and loses them in full screen.
pub fn corner() -> f32 {
    match CORNER.load(std::sync::atomic::Ordering::Relaxed) {
        0 => WINDOW_CORNER,
        _ => 0.,
    }
}

/// Reads the window's state once per frame, before anything paints with [`corner`].
pub fn sync_corner(window: &gpui_kit::Window) {
    let square = window.is_fullscreen()
        || (!cfg!(target_os = "macos")
            && (window.is_maximized()
                || BLURRED.load(std::sync::atomic::Ordering::Relaxed)
                || matches!(
                    window.window_decorations(),
                    gpui_kit::Decorations::Client { tiling } if tiling.is_tiled()
                )));
    CORNER.store(u32::from(square), std::sync::atomic::Ordering::Relaxed);
    // The kit's root surface and Linux frame follow the same corners (the system owns them on
    // macOS).
    gpui_kit::component::set_window_corner(if cfg!(target_os = "macos") {
        0.
    } else {
        corner()
    });
}

static BLURRED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Blurs the desktop behind the window (the acrylic background) or gives the plain transparent
/// window back. On Windows the blur fills the window's rectangle, so the window is drawn with
/// square corners while it is on (see [`sync_corner`]); macOS clips it to its own corners.
pub fn set_blurred(window: &mut gpui_kit::Window, blurred: bool) {
    BLURRED.store(blurred, std::sync::atomic::Ordering::Relaxed);
    window.set_background_appearance(if blurred {
        gpui_kit::WindowBackgroundAppearance::Blurred
    } else {
        gpui_kit::WindowBackgroundAppearance::Transparent
    });
    // Setting the appearance replaces the tint of the macOS window.
    #[cfg(target_os = "macos")]
    if !blurred && let Ok(native) = native_window(window) {
        // SAFETY: `native` is the live NSWindow of this window, on the main thread.
        unsafe { tint_background(native) };
    }
}

/// The native window of a GPUI window, on the main thread only.
#[cfg(target_os = "macos")]
fn native_window(window: &gpui_kit::Window) -> Result<cocoa::base::id, String> {
    use cocoa::base::{id, nil};
    use objc::{msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).map_err(|e| e.to_string())?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err("Expected AppKit window".into());
    };
    // The borrowed AppKit handle names a live NSView for the duration of this call.
    unsafe {
        let view = handle.ns_view.as_ptr() as id;
        let native: id = msg_send![view, window];
        if native == nil {
            return Err("GPUI view has no NSWindow".into());
        }
        Ok(native)
    }
}

/// The Win32 window of a GPUI window.
#[cfg(target_os = "windows")]
fn native_window(
    window: &gpui_kit::Window,
) -> Result<windows_sys::Win32::Foundation::HWND, String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).map_err(|e| e.to_string())?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return Err("Expected Win32 window".into());
    };
    Ok(handle.hwnd.get() as _)
}

/// Width the Windows caption buttons take at the top-right, with their margin on both sides;
/// zero elsewhere, where the traffic lights sit at the top-left.
pub fn caption_reserve() -> f32 {
    if cfg!(target_os = "windows") {
        WINDOWS_CAPTION_WIDTH + 2. * WINDOWS_CAPTION_MARGIN
    } else {
        0.
    }
}

pub const WINDOWS_CAPTION_WIDTH: f32 = 3. * 40. + 2. * 2.;
pub const WINDOWS_CAPTION_MARGIN: f32 = 10.;

/// Maximizes the window, or restores it when it is maximized. The Windows backend of GPUI
/// leaves `zoom_window` empty.
pub fn toggle_maximize(window: &mut gpui_kit::Window) {
    #[cfg(target_os = "windows")]
    if windows_toggle_maximize(window) {
        return;
    }
    window.zoom_window();
}

/// Mouse-down on app-drawn window chrome (header, brand, lyric overlay): a double click toggles
/// maximize, anything else starts dragging the window. macOS and Linux have both in GPUI; the
/// Windows backend leaves `start_window_move` and `titlebar_double_click` empty, and the window
/// has no system title bar, so there it asks the system to run its own move.
pub fn titlebar_mouse_down(window: &mut gpui_kit::Window, click_count: usize) {
    if click_count == 2 {
        #[cfg(target_os = "windows")]
        if windows_toggle_maximize(window) {
            return;
        }
        window.titlebar_double_click();
    } else {
        #[cfg(target_os = "windows")]
        if windows_drag(window) {
            return;
        }
        window.start_window_move();
    }
}

#[cfg(target_os = "windows")]
fn windows_drag(window: &gpui_kit::Window) -> bool {
    use windows_sys::Win32::{
        Foundation::POINT,
        UI::{
            Input::KeyboardAndMouse::ReleaseCapture,
            WindowsAndMessaging::{GetCursorPos, HTCAPTION, PostMessageW, SC_MOVE, WM_SYSCOMMAND},
        },
    };
    let Ok(hwnd) = native_window(window) else {
        return false;
    };
    // SAFETY: `hwnd` is the live window of this GPUI window; `point` is a valid out pointer.
    unsafe {
        let mut point = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut point) == 0 {
            return false;
        }
        // `SC_MOVE | HTCAPTION` is the system's mouse-driven move. Posting a
        // `WM_NCLBUTTONDOWN` instead would come back through the backend as one more app
        // mouse-down (with a click count of its own): it re-triggered this handler and
        // counted as a double click. The move loop must not start inside this handler
        // either, so post it; the button is still held when the message loop runs it.
        ReleaseCapture();
        let position = ((point.y as u16 as u32) << 16 | point.x as u16 as u32) as isize;
        PostMessageW(
            hwnd,
            WM_SYSCOMMAND,
            (SC_MOVE | HTCAPTION) as usize,
            position,
        ) != 0
    }
}

#[cfg(target_os = "windows")]
fn windows_toggle_maximize(window: &gpui_kit::Window) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsZoomed, SW_MAXIMIZE, SW_RESTORE, ShowWindowAsync,
    };
    let Ok(hwnd) = native_window(window) else {
        return false;
    };
    // SAFETY: `hwnd` is the live window of this GPUI window.
    unsafe {
        let command = if IsZoomed(hwnd) != 0 {
            SW_RESTORE
        } else {
            SW_MAXIMIZE
        };
        ShowWindowAsync(hwnd, command) != 0
    }
}

/// How many mouse clicks went to other applications since the start. A popup that has no
/// focus (the application is not frontmost) cannot see itself deactivated; it closes when this
/// number moves. A global monitor sees only events meant for other applications, so clicks in
/// this app's own windows and its tray icon do not count.
#[cfg(target_os = "macos")]
pub fn outside_clicks() -> u64 {
    use std::sync::{
        Once,
        atomic::{AtomicU64, Ordering},
    };
    static CLICKS: AtomicU64 = AtomicU64::new(0);
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        use block::ConcreteBlock;
        use objc::{class, msg_send, runtime::Object, sel, sel_impl};
        // NSEventMaskLeftMouseDown | RightMouseDown | OtherMouseDown
        let mask: u64 = (1 << 1) | (1 << 3) | (1 << 25);
        let block = ConcreteBlock::new(|_event: *mut Object| {
            CLICKS.fetch_add(1, Ordering::Relaxed);
        })
        .copy();
        // SAFETY: the handler only bumps a counter; the monitor lives for the whole process.
        unsafe {
            let _: *mut Object = msg_send![
                class!(NSEvent),
                addGlobalMonitorForEventsMatchingMask: mask
                handler: &*block
            ];
        }
        std::mem::forget(block);
    });
    CLICKS.load(Ordering::Relaxed)
}
#[cfg(not(target_os = "macos"))]
pub fn outside_clicks() -> u64 {
    0
}

/// The raw `HWND` the system media controls attach to; only Windows needs one.
#[cfg(target_os = "windows")]
pub fn window_handle(window: &gpui_kit::Window) -> Option<*mut std::ffi::c_void> {
    native_window(window)
        .ok()
        .map(|hwnd| hwnd as *mut std::ffi::c_void)
}
#[cfg(not(target_os = "windows"))]
pub fn window_handle(_: &gpui_kit::Window) -> Option<*mut std::ffi::c_void> {
    None
}

/// Makes the desktop lyric window an overlay like the original's: no titlebar controls or
/// shadow, a clear background, and it stays visible when the app is not frontmost (an `NSPanel`
/// hides on deactivate by default).
#[cfg(target_os = "macos")]
pub fn configure_overlay(window: &mut gpui_kit::Window) -> Result<(), String> {
    use cocoa::{
        appkit::{NSColor, NSWindow, NSWindowButton},
        base::{NO, YES, nil},
    };
    use objc::{msg_send, sel, sel_impl};
    let native = native_window(window)?;
    unsafe {
        for button in [
            NSWindowButton::NSWindowCloseButton,
            NSWindowButton::NSWindowMiniaturizeButton,
            NSWindowButton::NSWindowZoomButton,
        ] {
            let control = native.standardWindowButton_(button);
            if control != nil {
                let _: () = msg_send![control, setHidden: YES];
            }
        }
        // NSWindowTitleHidden
        let _: () = msg_send![native, setTitleVisibility: 1isize];
        native.setBackgroundColor_(NSColor::clearColor(nil));
        native.setHasShadow_(NO);
        let _: () = msg_send![native, setHidesOnDeactivate: NO];
    }
    Ok(())
}
/// Puts the system's blur of the desktop behind a borderless, transparent window, cut to the
/// same corner radius as the glass the window draws, and lets the system cast the shadow from
/// that shape. The renderer's own backdrop can only blur what its window painted, which in a
/// window of its own is nothing. Returns an error where there is no such blur, and the caller
/// then draws an opaque fill instead.
#[cfg(target_os = "macos")]
pub fn configure_glass_backdrop(window: &mut gpui_kit::Window, radius: f64) -> Result<(), String> {
    use cocoa::{
        appkit::{NSView, NSWindow},
        base::{YES, id, nil},
        foundation::NSString,
    };
    use objc::{class, msg_send, sel, sel_impl};
    let native = native_window(window)?;
    // SAFETY: `native` is the live NSWindow of this GPUI window, used on the main thread; the
    // effect view is retained by its superview.
    unsafe {
        let content: id = native.contentView();
        if content == nil {
            return Err("The window has no content view".into());
        }
        let frame_view: id = msg_send![content, superview];
        if frame_view == nil {
            return Err("The window has no frame view".into());
        }
        let effect: id = msg_send![class!(NSVisualEffectView), alloc];
        let effect: id = msg_send![effect, initWithFrame: NSView::bounds(content)];
        if effect == nil {
            return Err("No visual effect view".into());
        }
        // NSVisualEffectMaterialHUDWindow, behind the window, always active, dark like the
        // glass the interface draws on top of it.
        let _: () = msg_send![effect, setMaterial: 13isize];
        let _: () = msg_send![effect, setBlendingMode: 0isize];
        let _: () = msg_send![effect, setState: 1isize];
        let name = NSString::alloc(nil).init_str("NSAppearanceNameDarkAqua");
        let appearance: id = msg_send![class!(NSAppearance), appearanceNamed: name];
        if appearance != nil {
            let _: () = msg_send![effect, setAppearance: appearance];
        }
        // NSViewWidthSizable | NSViewHeightSizable
        let _: () = msg_send![effect, setAutoresizingMask: 18usize];
        let _: () = msg_send![effect, setWantsLayer: YES];
        let layer: id = msg_send![effect, layer];
        if layer != nil {
            let _: () = msg_send![layer, setCornerRadius: radius];
            let _: () = msg_send![layer, setMasksToBounds: YES];
        }
        // NSWindowBelow
        let _: () =
            msg_send![frame_view, addSubview: effect positioned: -1isize relativeTo: content];
        native.setHasShadow_(YES);
        let _: () = msg_send![native, invalidateShadow];
    }
    Ok(())
}
#[cfg(not(target_os = "macos"))]
pub fn configure_glass_backdrop(_: &mut gpui_kit::Window, _: f64) -> Result<(), String> {
    Err("This platform has no blur behind a window".into())
}

/// The window of the desktop lyric stays above the others, without a taskbar button or an
/// Alt+Tab entry, like the original's `skip_taskbar` + `always_on_top` window.
#[cfg(target_os = "windows")]
pub fn configure_overlay(window: &mut gpui_kit::Window) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, WS_EX_APPWINDOW, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW,
    };
    let hwnd = native_window(window)?;
    // SAFETY: `hwnd` is the live window of this GPUI window, used on its own thread.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let style =
            (style | (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as isize) & !(WS_EX_APPWINDOW as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    Ok(())
}
// Linux opens the window as a floating one already; nothing else is native to set.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn configure_overlay(_: &mut gpui_kit::Window) -> Result<(), String> {
    Ok(())
}

/// `set_ignore_cursor_events`: while on, the window lets every pointer event through to what is
/// behind it (the desktop lyric "lock").
#[cfg(target_os = "macos")]
pub fn set_click_through(window: &gpui_kit::Window, on: bool) -> Result<(), String> {
    use cocoa::{appkit::NSWindow, base::BOOL};
    let native = native_window(window)?;
    unsafe {
        native.setIgnoresMouseEvents_(on as BOOL);
    }
    Ok(())
}
#[cfg(target_os = "windows")]
pub fn set_click_through(window: &gpui_kit::Window, on: bool) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };
    let hwnd = native_window(window)?;
    let flags = (WS_EX_TRANSPARENT | WS_EX_LAYERED) as isize;
    // SAFETY: `hwnd` is the live window of this GPUI window, used on its own thread.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let style = if on { style | flags } else { style & !flags };
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
    }
    Ok(())
}
/// An empty X11 input shape: the window takes no pointer events. Wayland has no way for a
/// client to do this through its window handle here, so the lock reports an error there.
#[cfg(target_os = "linux")]
pub fn set_click_through(window: &gpui_kit::Window, on: bool) -> Result<(), String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::{
        connection::Connection,
        protocol::{
            shape::{ConnectionExt as _, SK, SO},
            xproto::ClipOrdering,
        },
    };
    let handle = HasWindowHandle::window_handle(window).map_err(|e| e.to_string())?;
    let id = match handle.as_raw() {
        RawWindowHandle::Xcb(handle) => handle.window.get(),
        RawWindowHandle::Xlib(handle) => handle.window as u32,
        _ => return Err("Click-through needs an X11 window".into()),
    };
    let (connection, _) = x11rb::connect(None).map_err(|e| e.to_string())?;
    if on {
        connection
            .shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[])
            .map_err(|e| e.to_string())?;
    } else {
        // No source bitmap: the input shape goes back to the window's own bounds.
        connection
            .shape_mask(SO::SET, SK::INPUT, id, 0, 0, x11rb::NONE)
            .map_err(|e| e.to_string())?;
    }
    connection.flush().map_err(|e| e.to_string())
}
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub fn set_click_through(_: &gpui_kit::Window, _: bool) -> Result<(), String> {
    Err("Click-through windows are not implemented on this platform yet".into())
}

/// Where the pointer is within the window, in logical pixels from its top-left corner, whether
/// or not the window takes pointer events (a click-through window cannot see its own pointer).
/// `None` where the platform cannot say.
#[cfg(target_os = "macos")]
pub fn cursor_in_window(window: &gpui_kit::Window) -> Option<(f32, f32)> {
    use cocoa::foundation::NSPoint;
    use objc::{msg_send, sel, sel_impl};
    let native = native_window(window).ok()?;
    // SAFETY: `native` is the live NSWindow of this GPUI window, used on the main thread.
    let point: NSPoint = unsafe { msg_send![native, mouseLocationOutsideOfEventStream] };
    // AppKit counts from the bottom-left corner.
    let height = f32::from(window.bounds().size.height);
    Some((point.x as f32, height - point.y as f32))
}
#[cfg(target_os = "windows")]
pub fn cursor_in_window(window: &gpui_kit::Window) -> Option<(f32, f32)> {
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect},
    };
    let hwnd = native_window(window).ok()?;
    let mut point = POINT { x: 0, y: 0 };
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `hwnd` is the live window of this GPUI window; both out pointers are valid.
    unsafe {
        if GetCursorPos(&mut point) == 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }
    }
    // Both are physical pixels.
    let scale = window.scale_factor();
    Some((
        (point.x - rect.left) as f32 / scale,
        (point.y - rect.top) as f32 / scale,
    ))
}
#[cfg(target_os = "linux")]
pub fn cursor_in_window(window: &gpui_kit::Window) -> Option<(f32, f32)> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::{
        connection::Connection as _, protocol::xproto::ConnectionExt as _,
        rust_connection::RustConnection,
    };
    thread_local! {
        static CONNECTION: Option<RustConnection> = x11rb::connect(None).ok().map(|(c, _)| c);
    }
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let id = match handle.as_raw() {
        RawWindowHandle::Xcb(handle) => handle.window.get(),
        RawWindowHandle::Xlib(handle) => handle.window as u32,
        _ => return None,
    };
    let scale = window.scale_factor();
    CONNECTION.with(|connection| {
        let reply = connection.as_ref()?.query_pointer(id).ok()?.reply().ok()?;
        Some((
            f32::from(reply.win_x) / scale,
            f32::from(reply.win_y) / scale,
        ))
    })
}
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub fn cursor_in_window(_: &gpui_kit::Window) -> Option<(f32, f32)> {
    None
}

/// Takes the window off the screen without closing it (`NSWindow.orderOut:`), the way the
/// original's tray mode hides the main window. Without the tray there would be no way back, so
/// callers only use it while a tray icon exists.
#[cfg(target_os = "macos")]
pub fn hide_window(window: &gpui_kit::Window) -> Result<(), String> {
    use cocoa::base::nil;
    use objc::{msg_send, sel, sel_impl};
    let native = native_window(window)?;
    unsafe {
        let _: () = msg_send![native, orderOut: nil];
    }
    Ok(())
}
#[cfg(target_os = "windows")]
pub fn hide_window(window: &gpui_kit::Window) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
    let hwnd = native_window(window)?;
    // SAFETY: `hwnd` is the live window of this GPUI window.
    unsafe {
        ShowWindow(hwnd, SW_HIDE);
    }
    Ok(())
}
/// GPUI cannot unmap a window on Linux (Wayland has no such request), so it is minimized; with
/// the tray's StatusNotifierItem the window is still reachable and off the screen.
#[cfg(target_os = "linux")]
pub fn hide_window(window: &gpui_kit::Window) -> Result<(), String> {
    window.minimize_window();
    Ok(())
}
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub fn hide_window(_: &gpui_kit::Window) -> Result<(), String> {
    Err("Hiding the window is not implemented on this platform yet".into())
}

/// Shows the window again and gives it the focus: brings the app forward, restores a minimized
/// window and puts it in front (`window.show(); window.set_focus()` of the original's tray click).
#[cfg(target_os = "macos")]
pub fn show_window(window: &gpui_kit::Window) -> Result<(), String> {
    use cocoa::{
        appkit::{NSApp, NSApplication},
        base::{BOOL, YES, id, nil},
    };
    use objc::{msg_send, sel, sel_impl};
    let native = native_window(window)?;
    unsafe {
        let miniaturized: BOOL = msg_send![native, isMiniaturized];
        if miniaturized == YES {
            let _: () = msg_send![native, deminiaturize: nil];
        }
        let app: id = NSApp();
        app.activateIgnoringOtherApps_(YES);
        let _: () = msg_send![native, makeKeyAndOrderFront: nil];
    }
    Ok(())
}
#[cfg(target_os = "windows")]
pub fn show_window(window: &gpui_kit::Window) -> Result<(), String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
    };
    let hwnd = native_window(window)?;
    // SAFETY: `hwnd` is the live window of this GPUI window.
    unsafe {
        let command = if IsIconic(hwnd) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        ShowWindow(hwnd, command);
        SetForegroundWindow(hwnd);
    }
    window.activate_window();
    Ok(())
}
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn show_window(window: &gpui_kit::Window) -> Result<(), String> {
    window.activate_window();
    Ok(())
}

/// The system's preferred language is not Chinese: what the original's `system` language does
/// (`zh*` is `zh-CN`, anything else `en-US`; Chinese when it cannot tell).
pub fn system_is_english() -> bool {
    match system_language() {
        Some(language) => !language.to_ascii_lowercase().starts_with("zh"),
        None => false,
    }
}

#[cfg(target_os = "macos")]
fn system_language() -> Option<String> {
    use cocoa::base::{id, nil};
    use objc::{class, msg_send, sel, sel_impl};
    use std::ffi::CStr;
    // SAFETY: plain message sends to Foundation classes; the returned strings are autoreleased
    // objects read immediately.
    unsafe {
        let languages: id = msg_send![class!(NSLocale), preferredLanguages];
        if languages == nil {
            return None;
        }
        let first: id = msg_send![languages, firstObject];
        if first == nil {
            return None;
        }
        let utf8: *const std::os::raw::c_char = msg_send![first, UTF8String];
        (!utf8.is_null()).then(|| CStr::from_ptr(utf8).to_string_lossy().into_owned())
    }
}
#[cfg(not(target_os = "macos"))]
fn system_language() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty() && value != "C" && value != "POSIX")
}
