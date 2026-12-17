//! 첫 실행 단계, 권장 모드와 키 설정.
// `Action`/`State` already name older types here, so the new ones are reached through their modules.
pub mod action;
pub mod alpha;
pub mod editor;
pub mod effect;
pub mod element;
pub mod hand;
pub mod install;
pub mod intro;
pub mod keys;
pub mod recommendations;
pub mod state;
pub mod update;
use crate::{installation::Installation, settings::Settings};
use serde::{Deserialize, Serialize};

/// The guide opens by itself once: when the person has neither seen it nor finished it.
pub fn first_run(prefs: &Settings) -> bool {
    !prefs.welcome_seen && !prefs.completed
}

/// The recommended mod is installed (enabled or not).
pub fn present(game: &Installation, key: Recommendation) -> bool {
    game.mods
        .iter()
        .any(|m| m.installed && m.id.eq_ignore_ascii_case(key.info().installed_id))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Welcome,
    Experience,
    Alpha,
    Installation,
    ModSettings,
    Route,
    Element,
    ElementKeys,
    Jrp,
    KeyBindings,
    Chatter,
    Effects,
    TufIntro,
    Tuf,
    More,
    Ready,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Route {
    Element,
    Jrp,
    Skip,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub step: Step,
    pub ready_back: Step,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route: Option<Route>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            step: Step::Welcome,
            ready_back: Step::Experience,
            route: None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Continue,
    Returning,
    New,
    Next,
    Defer,
    Back,
    Choose(Route),
}

impl Route {
    pub fn mods(self) -> &'static [Recommendation] {
        use Recommendation::*;
        match self {
            Self::Element => &[Element],
            Self::Jrp => &[Jrp, Chatter, Effects],
            Self::Skip => &[],
        }
    }
    pub fn more(self, element_enabled: bool) -> &'static [Recommendation] {
        use Recommendation::*;
        if self == Self::Jrp || element_enabled {
            &[Countdown, Calibration, Youtube]
        } else {
            &[Countdown, Calibration, Youtube, Effects]
        }
    }
    pub fn steps(self, alpha_installed: bool, jrp_installed: bool) -> Vec<Step> {
        use Step::*;
        let mut steps = vec![Welcome, Experience];
        if !alpha_installed {
            steps.push(Alpha)
        }
        steps.extend([Installation, ModSettings, Route]);
        match self {
            Self::Element => steps.extend([Element, ElementKeys]),
            Self::Jrp => {
                steps.push(Jrp);
                if jrp_installed {
                    steps.push(KeyBindings)
                }
                steps.extend([Chatter, Effects]);
            }
            Self::Skip => {}
        }
        steps.extend([TufIntro, Tuf, More, Ready]);
        steps
    }
}
impl State {
    /// 이전 설정에 경로가 없으면 현재 페이지로 추론한다.
    pub fn route(self) -> Route {
        self.route.unwrap_or(match self.step {
            Step::Jrp | Step::KeyBindings | Step::Chatter | Step::Effects => Route::Jrp,
            _ => Route::Element,
        })
    }
    pub fn transition(mut self, event: Event, alpha_installed: bool, jrp_installed: bool) -> Self {
        use Step::*;
        let steps = self.route().steps(alpha_installed, jrp_installed);
        let index = steps.iter().position(|s| *s == self.step);
        match event {
            Event::Continue => {
                if self.step == Welcome {
                    self.step = Experience
                }
            }
            Event::Returning => {
                return Self {
                    step: Ready,
                    ..Default::default()
                };
            }
            Event::New => {
                return Self {
                    step: if alpha_installed { Installation } else { Alpha },
                    ..Default::default()
                };
            }
            Event::Defer => {
                self.ready_back = self.step;
                self.step = Ready
            }
            Event::Choose(r) => {
                self.route = Some(r);
                self.ready_back = Route;
                self.step = match r {
                    self::Route::Element => Element,
                    self::Route::Jrp => Jrp,
                    self::Route::Skip => TufIntro,
                }
            }
            Event::Next => {
                self.ready_back = self.step;
                self.step = if self.step == Alpha {
                    Installation
                } else {
                    steps[index.map_or(0, |i| (i + 1).min(steps.len() - 1))]
                }
            }
            Event::Back => {
                self.step = if self.step == Ready {
                    self.ready_back
                } else {
                    steps[index.unwrap_or(0).saturating_sub(1).max(1)]
                }
            }
        }
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Recommendation {
    Jalib,
    Jrp,
    Chatter,
    TufLite,
    Tuf,
    Countdown,
    Calibration,
    Youtube,
    Effects,
    Ipc,
    Element,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecommendedMod {
    pub installed_id: &'static str,
    pub name: &'static str,
    pub slug: &'static str,
    pub dependencies: &'static [Recommendation],
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Setup {
    JrpDefaults,
    ChatterDefaults,
    JrpKeySync,
    TufOverlay,
    CountdownDefaults,
}
impl Recommendation {
    pub const ALL: [Self; 11] = {
        use Recommendation::*;
        [
            Jalib,
            Jrp,
            Chatter,
            TufLite,
            Tuf,
            Countdown,
            Calibration,
            Youtube,
            Effects,
            Ipc,
            Element,
        ]
    };
    pub const TUF: [Self; 2] = [Self::Tuf, Self::TufLite];
    pub fn info(self) -> RecommendedMod {
        use Recommendation::*;
        let (installed_id, name, slug) = match self {
            Jalib => ("JALib", "JALib", "jalib"),
            Jrp => ("JipperResourcePack", "JipperResourcePack", "jrp"),
            Chatter => (
                "KeyboardChatterBlocker",
                "Keyboard Chatter Blocker",
                "keyboardchatterblocker",
            ),
            TufLite => ("TUFHelperLite", "TUFHelperLite", "tufhelperlite"),
            Tuf => ("TUFHelper", "TUFHelper", "tufhelper"),
            Countdown => (
                "EnhancedCountdown",
                "Enhanced Countdown",
                "enhanced-countdown",
            ),
            Calibration => (
                "BetterCalibration",
                "Better Calibration",
                "bettercalibration",
            ),
            Youtube => ("YouTubeStream", "YouTubeStream", "youtubestream"),
            Effects => (
                "EnhancedEffectRemover",
                "Enhanced Effect Remover",
                "enhancedeffectremover",
            ),
            Ipc => ("AdofaiIpc", "ADOFAI IPC", "adofaiipc"),
            Element => ("Element", "Element", "element"),
        };
        RecommendedMod {
            installed_id,
            name,
            slug,
            dependencies: if matches!(self, Jrp | Calibration) {
                &[Jalib]
            } else {
                &[]
            },
        }
    }
    pub fn setup(self) -> Option<Setup> {
        Some(match self {
            Self::Jrp => Setup::JrpDefaults,
            Self::Chatter => Setup::ChatterDefaults,
            Self::Tuf => Setup::TufOverlay,
            Self::Countdown => Setup::CountdownDefaults,
            _ => return None,
        })
    }
}
impl State {
    /// 알파 설치를 확인한 직후에도 가이드를 떠나기 전까지 진행 위치를 유지한다.
    pub fn progress(self, alpha_installed: bool, jrp_installed: bool) -> (Option<usize>, usize) {
        let steps = self
            .route()
            .steps(alpha_installed && self.step != Step::Alpha, jrp_installed);
        (steps.iter().position(|s| *s == self.step), steps.len())
    }
}
