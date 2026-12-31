//! Heuristics for Unity Player.log and Unity Mod Manager's Log.txt.
//! Treat a logger's explicit level as authoritative. Many lines in Player.log
//! are untagged, so only infer a level from diagnostic-shaped messages.
use super::Severity::{self, Error, Warning};
use regex::Regex;
use std::sync::LazyLock;

fn level(tag: &str) -> Option<Severity> {
    if tag.len() > 16 {
        return None;
    }
    match tag.trim().to_ascii_lowercase().as_str() {
        "error" | "err" | "fatal" | "critical" | "exception" | "assert" | "panic" | "오류"
        | "에러" => Some(Error),
        "warning" | "warn" | "경고" => Some(Warning),
        _ => None,
    }
}

pub(super) fn severity(line: &str) -> Option<Severity> {
    static TIME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:[0-9]{4}-[0-9]{2}-[0-9]{2}[T ])?[0-9]{2}:[0-9]{2}:[0-9]{2}(?:[.,][0-9]+)?(?:Z|[+-][0-9]{2}:[0-9]{2})?\s+",
        )
        .unwrap()
    });
    let mut message = line.trim_start_matches([' ', '\t', '\u{feff}']);
    if let Some(time) = TIME.find(message) {
        message = message[time.end()..].trim_start();
    }
    // UMM may prefix the level with a mod name, timestamp and subsystem.
    while let Some((tag, rest)) = message.strip_prefix('[').and_then(|s| s.split_once(']')) {
        if let Some(level) = level(tag) {
            return Some(level);
        }
        message = rest.trim_start();
    }
    let message = message
        .split_once(" >> ")
        .map_or(message, |(_, body)| body.trim_start());
    let token = message.split([':', ' ', '\t', '：']).next()?;
    if let Some(level) = level(token) {
        let suffix = &message[token.len()..];
        if suffix.is_empty()
            || suffix.trim_start().starts_with([':', '：'])
            || (token.len() > 1 && token.bytes().all(|b| b.is_ascii_uppercase()))
        {
            return Some(level);
        }
    }

    if failure(message) {
        return Some(Error);
    }
    // These Unity and mod messages indicate lost data or degraded operation.
    // Successful fallback initialization and routine unloads are informational.
    if (message.starts_with("The referenced script ") && message.ends_with("is missing!"))
        || (message.contains("DOTWEEN") && message.contains("Max Tweens reached:"))
        || message.starts_with("Shader warning in ")
        || message.contains("installation is still missing after waiting")
        || message.contains("cancelled; hardware encoder was unavailable")
        || message.contains("will be saved without playable replay")
        || ((message.contains("input event reached ") || message.contains("input events reached "))
            && message.contains(" s late."))
        || message.starts_with("Discarded recording without a capture timeline anchor")
        || message.contains("finished after the run ended, so its value was not saved")
    {
        return Some(Warning);
    }
    None
}

fn failure(message: &str) -> bool {
    // Require a type name or an explicit exception heading. Unity also prints
    // ordinary messages about exception handling and paths to exception assets.
    static FAILURE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?:^|[\s(])[A-Za-z_][\w.]*Exception\s*(?::|$)",
            r"|(?i:^(?:unhandled exception|fatal error|assertion failed|shader error in |",
            r"failed to |could not load |unable to load |crash!!!|",
            r"dyld\[[0-9]+\]: (?:library not loaded|terminating)))",
        ))
        .unwrap()
    });
    if FAILURE.is_match(message) {
        return true;
    }
    // A gameplay result (result=failed) is not a failed operation. A nonempty
    // cause after "failed:" or in an error field is a different signal.
    static CAUSE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(?:^|\s)(?:failed\s*:\s*|error=)(\S+)").unwrap());
    CAUSE.captures_iter(message).any(|m| {
        let value = m[1].trim_matches([',', ';', '"', '\'']);
        !matches!(
            value.to_ascii_lowercase().as_str(),
            "" | "0" | "0.0" | "0x0" | "false" | "none" | "null" | "ok"
        )
    })
}

/// A stack frame can belong to an ordinary Debug.Log message. Only logger
/// frames that explicitly give a level can supply a missing one.
pub(super) enum Continuation {
    Frame(Option<Severity>),
    Detail,
}

pub(super) fn continuation(line: &str, parent: &str) -> Option<Continuation> {
    let s = line.trim();
    if s.starts_with('[') {
        return None;
    }
    // Mono sometimes writes a standalone heading before the exception type.
    // Never merge two independent exception headers just because they are adjacent.
    if parent.trim_end().ends_with("Unhandled Exception:")
        && s.split_once(':').is_some_and(|(name, _)| {
            name.ends_with("Exception") && !name.contains(char::is_whitespace)
        })
    {
        return Some(Continuation::Detail);
    }
    static FRAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"(?x)^ (?:",
            r"at\s+(?:\(wrapper\ |[^\s(]+(?:\s*\(|\s+\[0x)|[\w+]+\.[\w.+]+$)",
            r"|\(wrapper\ [^)]+\)",
            r"|[\w.$+/<>\x60\[\],-]+:[\w.$+/<>\x60\[\],-]+ \s* \(",
            r"|UnityEngine\.Debug\.Log\w* \s* \(",
            r"|[\w.$+/<>\x60\[\],-]+ \s* \(.*\) \s+ (?:\(at\ |\[0x|in\ )",
            r"|\(Filename:\ .* \ Line:\ [0-9]+\)",
            r"|0x[0-9a-fA-F]+\s+\((?:Unity|Mono|GameAssembly|Player)[^)]*\)",
            r")"
        ))
        .unwrap()
    });
    if FRAME.is_match(s) {
        let method = s.strip_prefix("at ").unwrap_or(s).split('(').next()?.trim();
        let level = match method {
            "UnityEngine.Debug:LogError"
            | "UnityEngine.Debug.LogError"
            | "UnityEngine.Debug:LogException"
            | "UnityEngine.Debug.LogException"
            | "UnityEngine.Debug:LogAssertion"
            | "UnityEngine.Debug.LogAssertion" => Some(Error),
            "UnityEngine.Debug:LogWarning" | "UnityEngine.Debug.LogWarning" => Some(Warning),
            _ => None,
        };
        return Some(Continuation::Frame(level));
    }
    if s.starts_with("--->")
        || s.starts_with("--- End of inner exception stack trace")
        || s.starts_with("--- End of stack trace from previous location")
        || s.starts_with("Caused by:")
        || s.starts_with("InnerException:")
        || s.starts_with("Rethrow as ")
        || s.starts_with("dyld[")
        || s.starts_with("Referenced from:")
        || s.starts_with("Reason:")
        || s.eq_ignore_ascii_case("stack trace:")
        || s.eq_ignore_ascii_case("stacktrace:")
        || s == "<---"
        || (s.starts_with("... ") && s.ends_with(" more"))
    {
        return Some(Continuation::Detail);
    }
    None
}
