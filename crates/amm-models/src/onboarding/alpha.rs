//! Steam 알파 가이드에서 사용하는 이미지 좌표와 강조 영역.
pub const ACCESS_CODE: &str = "thisisnotrhythmdoctor";
pub const ASPECT: f64 = 1.6;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Properties,
    Versions,
    Library,
}
impl Screen {
    pub fn size(self) -> (f64, f64) {
        match self {
            Self::Properties => (388., 206.),
            Self::Versions => (840., 599.),
            Self::Library => (790., 505.),
        }
    }
    pub fn scene_step(self, active: usize) -> usize {
        STEPS
            .iter()
            .enumerate()
            .filter(|(_, s)| s.screen == self)
            .min_by_key(|(i, _)| i.abs_diff(active))
            .unwrap()
            .0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
const fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Guide {
    pub key: &'static str,
    pub screen: Screen,
    pub focus: Rect,
    pub target: Rect,
}
pub const STEPS: [Guide; 5] = [
    Guide {
        key: "properties",
        screen: Screen::Properties,
        focus: rect(-24., -20., 436., 246.),
        target: rect(203., 162., 175., 37.),
    },
    Guide {
        key: "betas",
        screen: Screen::Versions,
        focus: rect(0., 79., 480., 300.),
        target: rect(6., 208., 189., 43.),
    },
    Guide {
        key: "code",
        screen: Screen::Versions,
        focus: rect(196., 205., 630., 393.75),
        target: rect(216., 484., 602., 96.),
    },
    Guide {
        key: "select",
        screen: Screen::Versions,
        focus: rect(212., 123., 500., 312.5),
        target: rect(219., 252., 482., 54.),
    },
    Guide {
        key: "update",
        screen: Screen::Library,
        focus: rect(0., 6., 790., 493.75),
        target: rect(39., 297., 436., 92.),
    },
];
pub struct View {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub target: Rect,
}
impl Guide {
    /// 이미지 레이어와 프레임 기준 백분율. 기본 화면비는 ASPECT.
    pub fn view(self, aspect: f64) -> View {
        let (w, h) = self.screen.size();
        let f = self.focus;
        let t = self.target;
        let span = f.width.max(f.height * aspect);
        let cx = f.x + f.width / 2.;
        let cy = f.y + f.height / 2.;
        View {
            x: (0.5 - cx / span) * 100.,
            y: w / h * (1. / (2. * aspect) - cy / span) * 100.,
            scale: w / span,
            target: rect(
                (0.5 + (t.x - cx) / span) * 100.,
                (0.5 + (t.y - cy) * aspect / span) * 100.,
                t.width / span * 100.,
                t.height * aspect / span * 100.,
            ),
        }
    }
}

/// 조회 오류가 있는 동안에는 이전 응답의 설치 여부를 신뢰하지 않는다.
pub fn ready(game: Option<&crate::installation::Installation>, failed: bool) -> bool {
    !failed && game.is_some_and(|g| g.detected && g.alpha_installed)
}
