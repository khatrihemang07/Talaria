//! Whose a host name is. Modules that decide whether two hosts are one site's use this one rule.

/// Under a two-letter ending these belong to the registry, as in `co.in` or `com.au`.
const SECOND: [&str; 16] = [
    "ac", "co", "com", "edu", "firm", "gen", "gov", "ind", "ltd", "ne", "net", "nic", "or", "org",
    "plc", "res",
];

/// The whole registered domain of a host: `jobs.example.co.in` is `example.co.in`. `None` for
/// what is not a domain name, such as an address in numbers. It knows the common two-part
/// endings only, not the public suffix list.
pub fn registered_domain(host: &str) -> Option<String> {
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    let labels: Vec<&str> = host.split('.').collect();
    let plain = |label: &&str| {
        !label.is_empty()
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    let numbers = labels
        .last()
        .is_some_and(|l| l.bytes().all(|b| b.is_ascii_digit()));
    if labels.len() < 2 || !labels.iter().all(plain) || numbers {
        return None;
    }
    let n = labels.len();
    let take = if labels[n - 1].len() == 2 && SECOND.contains(&labels[n - 2]) {
        3
    } else {
        2
    };
    (n >= take).then(|| labels[n - take..].join("."))
}

#[cfg(test)]
mod tests {
    use super::registered_domain;

    #[test]
    fn the_registered_domain_is_whole() {
        for (host, domain) in [
            ("example.com", Some("example.com")),
            ("Jobs.EU.Example.com.", Some("example.com")),
            ("careers.fieldnote.co.in", Some("fieldnote.co.in")),
            ("mail.acme.com.au", Some("acme.com.au")),
            ("a.b.acme.co.uk", Some("acme.co.uk")),
            ("amazon.jobs", Some("amazon.jobs")),
            ("co.in", None),
            ("localhost", None),
            ("127.0.0.1", None),
            ("exa mple.com", None),
            ("evil.com\\@example.com", None),
            ("a..com", None),
        ] {
            assert_eq!(registered_domain(host).as_deref(), domain, "{host}");
        }
    }
}
