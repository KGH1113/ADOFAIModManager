//! GPUI takes logical sizes. Use native work areas when the platform reports one.
use amm_domain::ui::window_sizing::{LogicalSize, Sizing, sizing};
use gpui::{
    App, Bounds, Pixels, Size, TitlebarOptions, Window, WindowBounds, WindowOptions, px, size,
};

/// GPUI draws the Windows caption in the space above the page toolbar.
pub(crate) const WINDOWS_TITLEBAR: bool = cfg!(windows);

fn logical(s: LogicalSize<f64>) -> Size<Pixels> {
    size(px(s.width as f32), px(s.height as f32))
}
fn plan(area: Size<Pixels>) -> Sizing {
    sizing((area.width.to_f64(), area.height.to_f64()), (0., 0.), 1.)
}

/// The size the window opens at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartSize {
    /// The size the sizing rules prefer.
    #[default]
    Initial,
    /// The smallest size the rules allow, for a compact layout.
    Minimum,
}

fn initial_size(policy: &Sizing, start: StartSize) -> LogicalSize<f64> {
    match start {
        StartSize::Minimum => policy.min,
        StartSize::Initial => policy.initial,
    }
}

pub fn options(cx: &App, start: StartSize) -> WindowOptions {
    let area = cx
        .primary_display()
        .map(|d| d.bounds().size)
        .unwrap_or(size(px(1920.), px(1080.)));
    let policy = plan(area);
    // AppKit rounds fractional edges outwards. An integral origin prevents an
    // odd-sized monitor from turning 1120×780 into a 1120×781 content area.
    let mut bounds = Bounds::centered(None, logical(initial_size(&policy, start)), cx);
    bounds.origin = bounds.origin.map(|v| v.floor());
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: cfg!(target_os = "linux").then(|| logical(policy.min)),
        titlebar: Some(TitlebarOptions {
            title: Some(crate::PRODUCT.into()),
            appears_transparent: cfg!(target_os = "macos") || WINDOWS_TITLEBAR,
            ..Default::default()
        }),
        app_id: Some(amm_domain::settings::ID.into()),
        show: cfg!(target_os = "linux"),
        focus: false,
        ..Default::default()
    }
}

#[derive(Default)]
pub struct Constraints {
    start: StartSize,
    last_area: Option<Bounds<Pixels>>,
    #[cfg(any(target_os = "linux", test))]
    last_resize: Option<(Size<Pixels>, Size<Pixels>)>,
}
impl Constraints {
    pub fn new(start: StartSize) -> Self {
        Self {
            start,
            ..Self::default()
        }
    }

    #[cfg(any(target_os = "linux", test))]
    fn request_resize(&mut self, current: Size<Pixels>, target: Size<Pixels>) -> bool {
        // i3 can acknowledge a resize with the same tiled size. Repeating
        // ConfigureWindow in that callback can starve the first paint.
        let request = (current != target).then_some((current, target));
        let changed = request != self.last_resize;
        self.last_resize = request;
        request.is_some() && changed
    }

    pub fn apply(&mut self, window: &mut Window, cx: &App) {
        let first = self.last_area.is_none();
        let area = native::work_area(window).or_else(|| window.display(cx).map(|d| d.bounds()));
        let Some(area) = area else { return };
        let changed = self.last_area.replace(area) != Some(area);
        let policy = plan(area.size);
        window.set_rem_size(px(16. * policy.zoom as f32));
        let current = window.viewport_size();
        #[cfg(debug_assertions)]
        if std::env::var_os("AMM_TRACE_WINDOW").is_some() {
            eprintln!(
                "viewport={current:?}, bounds={:?}, work={area:?}, scale={}",
                window.bounds(),
                window.scale_factor()
            );
        }
        let min = logical(policy.min);
        let max = logical(policy.max);
        let target = if first {
            logical(initial_size(&policy, self.start))
        } else {
            size(
                current.width.clamp(min.width, max.width),
                current.height.clamp(min.height, max.height),
            )
        };
        if changed {
            native::apply(window, area, target, min, max, first);
        }
        #[cfg(target_os = "linux")]
        let resize = self.request_resize(current, target);
        #[cfg(not(target_os = "linux"))]
        let resize = target != current;
        if resize {
            window.resize(target);
        }
    }
}

#[cfg(target_os = "macos")]
pub use native::move_window;
#[cfg(target_os = "macos")]
mod native {
    use super::*;
    use gpui::point;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSColor, NSView, NSWindow, NSWindowButton, NSWindowCollectionBehavior as Behavior,
    };
    use objc2_foundation::{NSPoint, NSSize};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    fn get(window: &Window) -> Option<Retained<NSWindow>> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(view) = handle.as_raw() else {
            return None;
        };
        // SAFETY: GPUI owns this AppKit NSView for the borrowed window's lifetime.
        // Window access occurs on the main thread, and window() retains its result.
        unsafe { view.ns_view.cast::<NSView>().as_ref().window() }
    }
    pub fn move_window(window: &Window) {
        if let Some(win) = get(window)
            && let Some(event) = win.currentEvent()
        {
            win.performWindowDragWithEvent(&event);
        }
    }
    pub fn work_area(window: &Window) -> Option<Bounds<Pixels>> {
        let rect = get(window)?.screen()?.visibleFrame();
        Some(Bounds::new(
            point(px(rect.origin.x as f32), px(rect.origin.y as f32)),
            size(px(rect.size.width as f32), px(rect.size.height as f32)),
        ))
    }
    pub fn apply(
        window: &Window,
        area: Bounds<Pixels>,
        target: Size<Pixels>,
        min: Size<Pixels>,
        max: Size<Pixels>,
        first: bool,
    ) {
        let Some(native) = get(window) else { return };
        let ns = |s: Size<Pixels>| NSSize::new(s.width.to_f64(), s.height.to_f64());
        native.setContentMinSize(NSSize::new(1., 1.));
        native.setContentMaxSize(ns(max));
        native.setContentMinSize(ns(min));
        if first {
            let other = native.collectionBehavior()
                & !(Behavior::FullScreenPrimary | Behavior::FullScreenAuxiliary);
            native.setCollectionBehavior(other | Behavior::FullScreenNone);
            if let Some(zoom) = native.standardWindowButton(NSWindowButton::ZoomButton) {
                zoom.setEnabled(false);
            }
            let color =
                NSColor::colorWithSRGBRed_green_blue_alpha(9. / 255., 13. / 255., 22. / 255., 1.);
            native.setBackgroundColor(Some(&color));
        }
        let old = native.frame().origin;
        let place = |position: f64, start: Pixels, space: Pixels, extent: Pixels| {
            let left = start.to_f64();
            let extra = (space - extent).to_f64().max(0.);
            if first {
                (left + extra / 2.).round()
            } else {
                position.clamp(left, left + extra)
            }
        };
        native.setFrameOrigin(NSPoint::new(
            place(old.x, area.origin.x, area.size.width, target.width),
            place(old.y, area.origin.y, area.size.height, target.height),
        ));
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use gpui::point;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    };

    fn get(window: &Window) -> Option<HWND> {
        let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        Some(handle.hwnd.get() as HWND)
    }
    pub fn work_area(window: &Window) -> Option<Bounds<Pixels>> {
        let hwnd = get(window)?;
        let mut monitor = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut inner = RECT::default();
        let mut outer = RECT::default();
        // SAFETY: HWND belongs to this live window. All output buffers are initialized.
        unsafe {
            if GetMonitorInfoW(
                MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            ) == 0
                || GetClientRect(hwnd, &mut inner) == 0
                || GetWindowRect(hwnd, &mut outer) == 0
            {
                return None;
            }
        }
        let r = monitor.rcWork;
        let scale = window.scale_factor();
        let dip = |v: i32| px(v as f32 / scale);
        Some(Bounds::new(
            point(dip(r.left), dip(r.top)),
            size(
                dip(r.right - r.left - (outer.right - outer.left - inner.right)),
                dip(r.bottom - r.top - (outer.bottom - outer.top - inner.bottom)),
            ),
        ))
    }
    pub fn apply(
        window: &Window,
        area: Bounds<Pixels>,
        target: Size<Pixels>,
        _: Size<Pixels>,
        _: Size<Pixels>,
        first: bool,
    ) {
        let Some(hwnd) = get(window) else { return };
        // SAFETY: only the style and position of this window are changed.
        unsafe {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) == 0 {
                return;
            }
            let style = GetWindowLongW(hwnd, GWL_STYLE);
            SetWindowLongW(hwnd, GWL_STYLE, style & !(WS_MAXIMIZEBOX as i32));
            let position = |value: i32, start: Pixels, space: Pixels, extent: Pixels| {
                let scale = window.scale_factor() as f64;
                let left = (start.to_f64() * scale).round() as i32;
                let extra = ((space - extent).to_f64() * scale).max(0.) as i32;
                if first {
                    left + extra / 2
                } else {
                    value.clamp(left, left + extra)
                }
            };
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                position(rect.left, area.origin.x, area.size.width, target.width),
                position(rect.top, area.origin.y, area.size.height, target.height),
                0,
                0,
                SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        }
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
mod native {
    use super::*;
    pub fn work_area(_: &Window) -> Option<Bounds<Pixels>> {
        None
    }
    pub fn apply(
        _: &Window,
        _: Bounds<Pixels>,
        _: Size<Pixels>,
        _: Size<Pixels>,
        _: Size<Pixels>,
        _: bool,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::{Constraints, px, size};

    #[test]
    fn a_tiling_manager_can_reject_a_resize_without_a_configure_loop() {
        let mut constraints = Constraints::default();
        let tiled = size(px(959.), px(539.));
        let target = size(px(936.), px(516.));
        assert!(constraints.request_resize(tiled, target));
        assert!(!constraints.request_resize(tiled, target));
        assert!(constraints.request_resize(size(px(960.), px(540.)), target));
        assert!(!constraints.request_resize(target, target));
        assert!(constraints.request_resize(tiled, target));
    }
}
