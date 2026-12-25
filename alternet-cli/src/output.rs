//! Formatting for the terminal.

use alternet_core::client::SiteInfo;

/// Text from the network must not be able to control the terminal.
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
        // Characters that reorder the text around them.
        .filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .collect()
}

pub fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    for unit in ["B", "KiB", "MiB", "GiB"] {
        if value < 1024.0 {
            return if unit == "B" {
                format!("{bytes} B")
            } else {
                format!("{value:.1} {unit}")
            };
        }
        value /= 1024.0;
    }
    format!("{value:.1} TiB")
}

/// `3 min ago`, for dates given in seconds since 1970.
pub fn age(then: u64) -> String {
    let secs = alternet_core::util::now_secs().saturating_sub(then);
    match secs {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86400 => format!("{} h ago", secs / 3600),
        _ => format!("{} days ago", secs / 86400),
    }
}

pub fn site(info: &SiteInfo) {
    println!("{}", info.uri);
    let title = if info.title.is_empty() {
        "(untitled)".into()
    } else {
        clean(&info.title)
    };
    println!("  {title}");
    if !info.description.is_empty() {
        println!("  {}", clean(&info.description).replace('\n', "\n  "));
    }
    let mut facts = vec![format!("version {}", info.version), age(info.published_at)];
    if info.encrypted {
        facts.push("encrypted".into());
    }
    if !info.tags.is_empty() {
        facts.push(format!("tags: {}", clean(&info.tags.join(", "))));
    }
    println!("  {}", facts.join(" · "));
    if let Some(contact) = &info.contact {
        println!("  contact: {contact}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_control_is_removed() {
        assert_eq!(clean("a\u{1b}[2Jb\u{202e}c\nd"), "a[2Jbc\nd");
        assert_eq!(size(1536), "1.5 KiB");
        assert_eq!(size(12), "12 B");
    }
}
