//! Reads Xray/v2fly `geosite.dat` (a protobuf `GeoSiteList`) without a protobuf dependency, and
//! finds the service group a site belongs to, so a browser site rule ("chatgpt.com through the
//! VPN") can also cover the domains that service loads from (openai.com, oaistatic.com, …).
//!
//! ```text
//! GeoSiteList { repeated GeoSite entry = 1; }
//! GeoSite     { string country_code = 1; repeated Domain domain = 2; }
//! Domain      { Type type = 1; string value = 2; repeated Attribute attribute = 3; }
//! Type        { Plain = 0 (keyword); Regex = 1; Domain = 2 (domain + subdomains); Full = 3; }
//! ```

/// How a group entry matches, as `per_app_domains` spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    Keyword,
    Regex,
    Suffix,
    Full,
}

impl Match {
    pub fn as_setting(self) -> &'static str {
        match self {
            Match::Keyword => "keyword",
            Match::Regex => "regex",
            Match::Suffix => "suffix",
            Match::Full => "domain",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: Match,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub code: String,
    pub entries: Vec<Entry>,
}

fn varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let mut out = 0u64;
    for shift in (0..64).step_by(7) {
        let byte = *bytes.get(*at)?;
        *at += 1;
        out |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(out);
        }
    }
    None
}

/// The fields of one protobuf message: (field number, varint value, length-delimited bytes).
fn fields(bytes: &[u8]) -> Option<Vec<(u64, u64, &[u8])>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let key = varint(bytes, &mut at)?;
        match key & 7 {
            0 => out.push((key >> 3, varint(bytes, &mut at)?, &bytes[0..0])),
            2 => {
                let len = varint(bytes, &mut at)? as usize;
                let body = bytes.get(at..at.checked_add(len)?)?;
                at += len;
                out.push((key >> 3, 0, body));
            }
            1 => at += 8,
            5 => at += 4,
            _ => return None,
        }
    }
    Some(out)
}

/// Every group in a `geosite.dat`. `None` when the bytes are not a geosite list.
pub fn parse(bytes: &[u8]) -> Option<Vec<Group>> {
    let mut groups = Vec::new();
    for (field, _, site) in fields(bytes)? {
        if field != 1 {
            continue;
        }
        let mut code = String::new();
        let mut entries = Vec::new();
        for (field, _, body) in fields(site)? {
            match field {
                1 => code = String::from_utf8_lossy(body).to_ascii_lowercase(),
                2 => {
                    let mut kind = 0;
                    let mut value = String::new();
                    for (field, number, body) in fields(body)? {
                        match field {
                            1 => kind = number,
                            2 => value = String::from_utf8_lossy(body).into_owned(),
                            _ => {}
                        }
                    }
                    let kind = match kind {
                        0 => Match::Keyword,
                        1 => Match::Regex,
                        2 => Match::Suffix,
                        _ => Match::Full,
                    };
                    // Domains are case-insensitive; a regex keeps its case (`\S` is not `\s`).
                    if kind != Match::Regex {
                        value = value.to_ascii_lowercase();
                    }
                    if !value.is_empty() {
                        entries.push(Entry { kind, value });
                    }
                }
                _ => {}
            }
        }
        if !code.is_empty() {
            groups.push(Group { code, entries });
        }
    }
    Some(groups)
}

/// Umbrella lists (thousands of unrelated domains) are never a site's "service".
fn is_umbrella(code: &str) -> bool {
    code.starts_with("category-") || code.starts_with("geolocation-") || code.starts_with("tld-") || code.contains('!') || code == "private"
}

/// The service group for `host` (a site rule's domain): the smallest non-umbrella group with a
/// suffix or full entry equal to `host` or a parent of it. A bare TLD entry (`example`, `ir`) never
/// makes a group a site's service. `None` when no group lists it.
pub fn service_group<'a>(groups: &'a [Group], host: &str) -> Option<&'a Group> {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    let covers = |entry: &Entry| match entry.kind {
        Match::Suffix => entry.value.contains('.') && (host == entry.value || host.ends_with(&format!(".{}", entry.value))),
        Match::Full => host == entry.value,
        _ => false,
    };
    groups
        .iter()
        .filter(|group| !is_umbrella(&group.code) && group.entries.iter().any(covers))
        .min_by_key(|group| (group.entries.len(), group.code.clone()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn put_varint(out: &mut Vec<u8>, mut value: u64) {
        loop {
            let byte = (value & 0x7f) as u8;
            value >>= 7;
            if value == 0 {
                out.push(byte);
                return;
            }
            out.push(byte | 0x80);
        }
    }

    fn put_bytes(out: &mut Vec<u8>, field: u64, body: &[u8]) {
        put_varint(out, field << 3 | 2);
        put_varint(out, body.len() as u64);
        out.extend_from_slice(body);
    }

    /// A `geosite.dat` with the given groups: (code, [(type, value)]).
    pub(crate) fn encode(groups: &[(&str, &[(u64, &str)])]) -> Vec<u8> {
        let mut list = Vec::new();
        for (code, entries) in groups {
            let mut site = Vec::new();
            put_bytes(&mut site, 1, code.as_bytes());
            for (kind, value) in *entries {
                let mut domain = Vec::new();
                put_varint(&mut domain, 1 << 3);
                put_varint(&mut domain, *kind);
                put_bytes(&mut domain, 2, value.as_bytes());
                put_bytes(&mut domain, 3, b"\x0a\x03ads");
                put_bytes(&mut site, 2, &domain);
            }
            put_bytes(&mut list, 1, &site);
        }
        list
    }

    pub(crate) fn sample() -> Vec<u8> {
        encode(&[
            ("CATEGORY-AI-!CN", &[(2, "chatgpt.com"), (2, "claude.ai")]),
            ("GEOLOCATION-!CN", &[(2, "chatgpt.com"), (2, "x.com"), (2, "twimg.com"), (2, "openai.com")]),
            ("OPENAI", &[(2, "chatgpt.com"), (2, "openai.com"), (2, "oaistatic.com"), (3, "openaicom.imgix.net"), (1, "^chatgpt-async-\\S+\\.azure\\.com$")]),
            ("X", &[(2, "x.com"), (2, "twimg.com"), (2, "x.ai"), (2, "grok.com")]),
            ("TWITTER", &[(2, "x.com"), (2, "twimg.com"), (2, "t.co")]),
            ("PRIVATE", &[(2, "example"), (2, "local")]),
            ("ZZ-TLD-LIKE", &[(2, "example"), (2, "test")]),
        ])
    }

    #[test]
    fn parses_groups_types_and_lowercases() {
        let groups = parse(&sample()).unwrap();
        assert_eq!(groups.len(), 7);
        let openai = groups.iter().find(|g| g.code == "openai").unwrap();
        assert_eq!(openai.entries[0], Entry { kind: Match::Suffix, value: "chatgpt.com".into() });
        assert_eq!(openai.entries[3].kind, Match::Full);
        assert_eq!(openai.entries[4], Entry { kind: Match::Regex, value: "^chatgpt-async-\\S+\\.azure\\.com$".into() }, "regex keeps its case");
    }

    #[test]
    fn picks_the_smallest_service_group_not_an_umbrella() {
        let groups = parse(&sample()).unwrap();
        assert_eq!(service_group(&groups, "chatgpt.com").unwrap().code, "openai");
        assert_eq!(service_group(&groups, "www.chatgpt.com.").unwrap().code, "openai", "subdomain of a listed suffix");
        assert_eq!(service_group(&groups, "x.com").unwrap().code, "twitter", "smaller of twitter / x");
        assert_eq!(service_group(&groups, "openaicom.imgix.net").unwrap().code, "openai", "full entry");
        assert!(service_group(&groups, "imgix.net").is_none(), "a full entry does not cover its parent");
        assert!(service_group(&groups, "claude.ai").is_none(), "only an umbrella lists it");
        assert!(service_group(&groups, "example.org").is_none());
        assert!(service_group(&groups, "bank.example").is_none(), "reserved names and bare TLD entries are no service");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse(b"\x0a\xff\xff\xff\xff\x0f").is_none());
        assert_eq!(parse(b"").unwrap().len(), 0);
    }
}
