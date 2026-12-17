//! Reads from the operating system that the domain is not allowed to do itself.
pub mod links;
#[cfg(any(target_os = "linux", test))]
pub mod linux_package;
pub mod steam;

/// The operating system's locale, such as `ko-KR`. Pass it to `Locale::new` as `system`.
pub fn system_locale() -> Option<String> {
    sys_locale::get_locale()
}
