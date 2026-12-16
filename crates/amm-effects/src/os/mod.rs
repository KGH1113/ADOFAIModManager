//! Reads from the operating system that the domain is not allowed to do itself.

/// The operating system's locale, such as `ko-KR`. Pass it to `Locale::new` as `system`.
pub fn system_locale() -> Option<String> {
    sys_locale::get_locale()
}
