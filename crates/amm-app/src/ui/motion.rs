#[cfg(target_os = "macos")]
pub(crate) fn reduce_motion() -> bool {
    use objc2::{
        class, msg_send,
        runtime::{AnyObject, Bool},
    };
    // SAFETY: called on the main thread. NSWorkspace owns sharedWorkspace.
    unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let value: Bool = msg_send![workspace, accessibilityDisplayShouldReduceMotion];
        value.as_bool()
    }
}
#[cfg(windows)]
pub(crate) fn reduce_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled = 1i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL.
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0) != 0
            && enabled == 0
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn reduce_motion() -> bool {
    std::env::var("GTK_ENABLE_ANIMATIONS").as_deref() == Ok("0")
}

// Invert the time axis of a CSS cubic-bezier before sampling its value.
pub(crate) fn bezier(x: f32, [x1, y1, x2, y2]: [f32; 4]) -> f32 {
    if x <= 0. || x >= 1. {
        return x.clamp(0., 1.);
    }
    let cubic = |t: f32, a: f32, b: f32| {
        3. * (1. - t).powi(2) * t * a + 3. * (1. - t) * t * t * b + t * t * t
    };
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..12 {
        let mid = (lo + hi) * 0.5;
        if cubic(mid, x1, x2) < x {
            lo = mid
        } else {
            hi = mid
        }
    }
    cubic((lo + hi) * 0.5, y1, y2)
}
