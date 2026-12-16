#[derive(Debug, PartialEq, Clone, Copy)]
pub struct LogicalSize<T> {
    pub width: T,
    pub height: T,
}
impl<T> LogicalSize<T> {
    pub fn new(width: T, height: T) -> Self {
        Self { width, height }
    }
}

const MIN: (f64, f64) = (900.0, 560.0);
const DEFAULT: (f64, f64) = (1120.0, 780.0);
const MAX: (f64, f64) = (1240.0, 860.0);
const MARGIN: f64 = 12.0;

#[derive(Debug)]
pub struct Sizing {
    pub min: LogicalSize<f64>,
    pub initial: LogicalSize<f64>,
    pub max: LogicalSize<f64>,
    pub zoom: f64,
}

pub fn sizing(work: (f64, f64), frame: (f64, f64), scale: f64) -> Sizing {
    let available = (
        ((work.0 - frame.0) / scale - MARGIN * 2.0).floor().max(1.0),
        ((work.1 - frame.1) / scale - MARGIN * 2.0).floor().max(1.0),
    );
    // Only displays smaller than the supported layout use uniform UI scaling.
    // Relaxing the native minimum alone would clip the content on high-DPI screens.
    let zoom = (available.0 / MIN.0).min(available.1 / MIN.1).min(1.0);
    let fit = |size: (f64, f64)| {
        LogicalSize::new(
            (size.0 * zoom).min(available.0),
            (size.1 * zoom).min(available.1),
        )
    };
    Sizing {
        min: fit(MIN),
        initial: fit(DEFAULT),
        max: fit(MAX),
        zoom,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_display_keeps_default_and_tight_limits() {
        let plan = sizing((1920.0, 1040.0), (16.0, 39.0), 1.0);
        assert_eq!(plan.initial, LogicalSize::new(DEFAULT.0, DEFAULT.1));
        assert_eq!(plan.min, LogicalSize::new(MIN.0, MIN.1));
        assert_eq!(plan.max, LogicalSize::new(MAX.0, MAX.1));
        assert_eq!(plan.zoom, 1.0);
    }

    #[test]
    fn low_resolution_excludes_taskbar_frame_and_margin() {
        let plan = sizing((1366.0, 728.0), (16.0, 39.0), 1.0);
        assert_eq!(plan.initial, LogicalSize::new(1120.0, 665.0));
        assert_eq!(plan.max.height, 665.0);
        assert_eq!(plan.zoom, 1.0);
    }

    #[test]
    fn high_dpi_and_tiny_displays_keep_layout_proportional() {
        for (work, frame, scale) in [
            ((1366.0, 728.0), (20.0, 49.0), 1.25),
            ((1920.0, 1000.0), (32.0, 78.0), 2.0),
            ((800.0, 560.0), (16.0, 39.0), 1.0),
        ] {
            let plan = sizing(work, frame, scale);
            assert!(plan.zoom < 1.0);
            assert!((plan.min.width / plan.zoom - MIN.0).abs() < 0.001);
            assert!((plan.min.height / plan.zoom - MIN.1).abs() < 0.001);
            assert!(plan.min.width <= plan.initial.width && plan.initial.width <= plan.max.width);
            assert!(
                plan.min.height <= plan.initial.height && plan.initial.height <= plan.max.height
            );
            assert!(plan.max.width * scale + frame.0 <= work.0);
            assert!(plan.max.height * scale + frame.1 <= work.1);
        }
    }
}
