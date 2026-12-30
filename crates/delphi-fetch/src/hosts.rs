//! The exact host of an address, moved with the fetcher (delphi): [`host_of`] from the engine's `source_triage.rs`, and the two
//! helpers it called from `verify_source.rs` (`authority_of`, `after_scheme`). Moved as they were, except that `after_scheme` loses its
//! test-only fixture branch, which served `verify_source`'s own tests (notes/PROVENANCE.md, "Fetch and readers").

fn after_scheme(url: &str) -> Option<&str> {
    url.strip_prefix("https://")
}

/// The authority part (`user@host:port`) of an `https` address, or `None`.
pub fn authority_of(url: &str) -> Option<&str> {
    let rest = after_scheme(url)?;
    let authority = rest.split(['/', '?', '#']).next()?;
    (!authority.is_empty()).then_some(authority)
}

/// The exact host of a fetched address, as a trust entry would name it: lower case, ASCII (punycode for an internationalised name),
/// without a trailing dot. A numeric port and a `user@` part are dropped, never kept or shown (`specs/098` §22.2 item 1). `None` for
/// an address with no host, an IP address, an internal name, or a name that after IDNA holds anything but lower-case letters, digits,
/// `.` and `-` (a control character included).
pub fn host_of(url: &str) -> Option<String> {
    let authority = authority_of(url)?;
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    if authority.is_empty() || authority.starts_with('[') {
        return None;
    }
    let name = match authority.rsplit_once(':') {
        Some((h, port)) if port.chars().all(|c| c.is_ascii_digit()) => h,
        _ => authority,
    };
    let name = name.trim_end_matches('.');
    let h = if name.is_ascii() { name.to_ascii_lowercase() } else { idna::domain_to_ascii(name).ok()? };
    let shaped = !h.is_empty() && h.len() <= 253 && h.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-') && !h.starts_with('.') && !h.contains("..");
    (shaped && !crate::research::trusted::is_internal_host(&h)).then_some(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three `host_of` assertions of `source_triage.rs`'s counting test, moved as they were.
    #[test]
    fn host_of_keeps_the_ascii_host_without_port_or_user() {
        assert_eq!(host_of("https://Bücher.Example:8443/x"), Some("xn--bcher-kva.example".to_string()), "an IDN is kept in its ASCII form, without the port");
        assert_eq!((host_of("https://[::1]/x"), host_of("https://localhost/")), (None, None));
        assert_eq!(host_of("https://u@pub.example/").as_deref(), Some("pub.example"), "a user part is dropped (specs/098 §22.2)");
    }
}
