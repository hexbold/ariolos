//! What the cross-checks against an installed LilyPond share.

use std::process::Command;

/// LilyPond 2.26 or later is installed. The fixtures state `\version "2.26.0"`, and an older
/// LilyPond refuses them.
pub fn has_lilypond() -> bool {
    let Ok(out) = Command::new("lilypond").arg("--version").output() else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let version = text
        .split_whitespace()
        .find(|word| word.starts_with(|c: char| c.is_ascii_digit()));
    let mut numbers = version.unwrap_or("").split('.').map(|n| n.parse().ok());
    let found: (Option<u32>, Option<u32>) = (numbers.next().flatten(), numbers.next().flatten());
    found >= (Some(2), Some(26))
}
