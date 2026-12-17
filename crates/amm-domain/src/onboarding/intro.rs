//! TUF 소개의 슬라이드 이동, 난이도 범위, 미리보기 재생 정책.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slide {
    Home,
    Levels,
    Difficulty,
    Scores,
    Community,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Navigation {
    Previous,
    Next,
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    Stay,
    Move { focus_heading: bool },
    Continue,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Home,
    Community,
    Resources,
}
impl Link {
    pub fn url(self, locked: bool) -> Option<&'static str> {
        if locked {
            return None;
        }
        Some(match self {
            Self::Home => "https://tuforums.com",
            Self::Community => "https://discord.gg/TKdpbUUfUa",
            Self::Resources => "https://tuforums.com/resources",
        })
    }
}
#[derive(Clone, Debug, Default)]
pub struct Intro {
    index: usize,
    pub difficulty: Difficulty,
}
impl Intro {
    pub const SLIDES: [Slide; 5] = [
        Slide::Home,
        Slide::Levels,
        Slide::Difficulty,
        Slide::Scores,
        Slide::Community,
    ];
    pub fn slide(&self) -> Slide {
        Self::SLIDES[self.index]
    }
    /// 슬라이더, 탭, 수정 키 조합에서 처리하는 방향키는 부모에게 전달하지 않는다.
    pub fn navigate(&mut self, event: Navigation, locked: bool, key_claimed: bool) -> Transition {
        use Navigation::*;
        let keyboard = matches!(event, Left | Right);
        if locked || keyboard && key_claimed {
            return Transition::Stay;
        }
        if event == Next && self.slide() == Slide::Community {
            return Transition::Continue;
        }
        let target = if matches!(event, Left | Previous) {
            self.index.checked_sub(1)
        } else {
            Some(self.index + 1)
        };
        let Some(index) = target.filter(|i| *i < Self::SLIDES.len()) else {
            return Transition::Stay;
        };
        self.index = index;
        self.difficulty = Difficulty::default();
        Transition::Move {
            focus_heading: keyboard,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    P,
    G,
    U,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Special {
    P0,
    Qq,
    Unranked,
    Censored,
    Impossible,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Main,
    Quantum,
    Other,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Mode(Mode),
    Tier(Tier),
    Value(u8),
    Special(Special),
    Home,
    End,
    Left,
    Right,
}
#[derive(Clone, Debug)]
pub struct Difficulty {
    mode: Mode,
    tier: Tier,
    rating: u8,
    quantum: u8,
    special: Special,
}
impl Default for Difficulty {
    fn default() -> Self {
        Self {
            mode: Mode::Main,
            tier: Tier::P,
            rating: 10,
            quantum: 2,
            special: Special::P0,
        }
    }
}
impl Difficulty {
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn tiers(&self) -> &'static [Tier] {
        use Tier::*;
        match self.mode {
            Mode::Main => &[P, G, U],
            Mode::Quantum => &[G, U],
            Mode::Other => &[],
        }
    }
    pub fn change(&mut self, control: Control, locked: bool) {
        if locked {
            return;
        }
        let modes = [Mode::Main, Mode::Quantum, Mode::Other];
        match control {
            Control::Mode(mode) => self.mode = mode,
            Control::Home => self.mode = Mode::Main,
            Control::End => self.mode = Mode::Other,
            Control::Left => self.mode = modes[(self.mode as usize + 2) % 3],
            Control::Right => self.mode = modes[(self.mode as usize + 1) % 3],
            Control::Tier(tier) if self.tiers().contains(&tier) => self.tier = tier,
            Control::Value(v) if self.mode == Mode::Quantum => self.quantum = v.min(4),
            Control::Value(v) if self.mode == Mode::Main => self.rating = v.clamp(1, 20),
            Control::Special(s) if self.mode == Mode::Other => self.special = s,
            _ => {}
        }
    }
    pub fn slider(&self) -> Option<(u8, u8)> {
        match self.mode {
            Mode::Main => Some((1, 20)),
            Mode::Quantum => Some((0, 4)),
            Mode::Other => None,
        }
    }
    fn active_tier(&self) -> Tier {
        if self.mode == Mode::Quantum && self.tier == Tier::P {
            Tier::G
        } else {
            self.tier
        }
    }
    pub fn icon(&self) -> String {
        match self.mode {
            Mode::Main => format!("{:?}{}", self.tier, self.rating),
            Mode::Quantum => format!("{:?}Q{}", self.active_tier(), self.quantum),
            Mode::Other => format!("{:?}", self.special),
        }
    }
    pub fn range(&self) -> Option<String> {
        let (a, b) = match self.mode {
            Mode::Main => (1, 20),
            Mode::Quantum => (self.quantum * 4 + 1, self.quantum * 4 + 4),
            Mode::Other => return None,
        };
        let t = self.active_tier();
        Some(format!("{t:?}{a} — {t:?}{b}"))
    }
    pub fn special_key(&self) -> Option<String> {
        (self.mode == Mode::Other)
            .then(|| format!("onboarding.tufIntro.difficulty.{:?}.name", self.special))
    }
}
/// 초 단위 원본 타임라인을 유지한다. 0초부터 시작하는 동영상은 플레이어의 반복 기능을 쓴다.
#[derive(Debug, PartialEq)]
pub struct Playback {
    pub autoplay: bool,
    pub looping: bool,
    pub play: bool,
    pub seek: Option<f64>,
}
pub fn playback(start: f64, current: f64, visible: bool, metadata: bool, ended: bool) -> Playback {
    let trimmed = start > 0.;
    Playback {
        autoplay: visible && !trimmed,
        looping: !trimmed,
        play: visible && (!trimmed || metadata),
        seek: (trimmed && metadata && (ended || current < start)).then_some(start),
    }
}

/// The rating the emblem shows: the number in the icon's name.
pub fn rating(d: &Difficulty) -> u8 {
    d.icon()
        .trim_start_matches(|ch: char| !ch.is_ascii_digit())
        .parse()
        .unwrap_or_default()
}
