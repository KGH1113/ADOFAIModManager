//! Small values the update state machine uses in place of gpui-updater's types, so the domain
//! does not depend on it. `amm-effects/src/updater/convert.rs` converts both ways.
use std::{cmp::Ordering, fmt, str::FromStr};

/// A semantic version. Ordering follows semver precedence: the numbers first, then a version
/// without a pre-release is newer than one with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// Everything after the numbers, such as `-beta.1+abc`. Empty for a plain release.
    pub rest: String,
}

impl Version {
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
            rest: String::new(),
        }
    }
    fn pre(&self) -> Option<&str> {
        let rest = self.rest.strip_prefix('-')?;
        Some(rest.split('+').next().unwrap_or_default())
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}.{}{}",
            self.major, self.minor, self.patch, self.rest
        )
    }
}

impl FromStr for Version {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let (numbers, rest) = match text.find(['-', '+']) {
            Some(i) => text.split_at(i),
            None => (text, ""),
        };
        let mut parts = numbers.split('.').map(|part| part.parse::<u64>());
        let mut next = || {
            parts
                .next()
                .and_then(Result::ok)
                .ok_or_else(|| format!("not a semantic version: {text}"))
        };
        let version = Self {
            major: next()?,
            minor: next()?,
            patch: next()?,
            rest: rest.into(),
        };
        if numbers.split('.').count() != 3 {
            return Err(format!("not a semantic version: {text}"));
        }
        Ok(version)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre(), other.pre()) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Network,
    Metadata,
    Verification,
    Location,
    Permission,
    Install,
    Unsupported,
    Cancelled,
    Other,
}

/// What failed and the message to log. The screens never show the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateError {
    kind: ErrorKind,
    message: String,
}

impl UpdateError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// What the update driver reports. Mirrors gpui-updater's status.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(Version),
    Downloading {
        downloaded: u64,
        total: Option<u64>,
    },
    Installing,
    Staged(Version),
    Errored(UpdateError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_parse_print_and_order_like_semver() {
        let v: Version = "0.3.2".parse().unwrap();
        assert_eq!(v, Version::new(0, 3, 2));
        assert_eq!(v.to_string(), "0.3.2");
        assert_eq!(
            "1.2.3-beta.1+abc".parse::<Version>().unwrap().to_string(),
            "1.2.3-beta.1+abc"
        );
        assert!(Version::new(0, 3, 10) > Version::new(0, 3, 9));
        assert!("1.0.0-rc.1".parse::<Version>().unwrap() < Version::new(1, 0, 0));
        assert!("1.0.0+build".parse::<Version>().unwrap() == "1.0.0+build".parse().unwrap());
        for bad in ["", "1", "1.2", "1.2.x", "1.2.3.4"] {
            assert!(bad.parse::<Version>().is_err(), "{bad}");
        }
    }
}
