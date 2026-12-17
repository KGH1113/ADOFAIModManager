//! Names for tracing. `AMM_TRACE_ACTIONS=1` prints them as `action Logs::Load`.

/// `names!("Logs", Action, Load, Copy)` writes `Action::name()`, which returns
/// `"Logs::Load"` or `"Logs::Copy"` whatever the variant carries. Name every variant.
/// With no variants (an unmigrated feature) it writes the empty-enum version.
macro_rules! names {
    ($feature:literal, $ty:ty) => {
        impl $ty {
            pub fn name(&self) -> &'static str {
                match *self {}
            }
        }
    };
    ($feature:literal, $ty:ty, $($variant:ident),+ $(,)?) => {
        impl $ty {
            pub fn name(&self) -> &'static str {
                match self {
                    $(Self::$variant { .. } => concat!($feature, "::", stringify!($variant)),)+
                }
            }
        }
    };
}
pub(crate) use names;
