//! Links, what a posting is by its address, and whether two of them are one.

/// Hosts whose first path segment names the company, with the segments to skip before it.
const PATH_SLUG: [(&str, usize); 14] = [
    ("jobs.ashbyhq.com", 0),
    ("jobs.eu.ashbyhq.com", 0),
    ("jobs.lever.co", 0),
    ("jobs.eu.lever.co", 0),
    ("boards.greenhouse.io", 0),
    ("job-boards.greenhouse.io", 0),
    ("job-boards.eu.greenhouse.io", 0),
    ("jobs.smartrecruiters.com", 0),
    ("careers.smartrecruiters.com", 0),
    ("apply.workable.com", 0),
    ("careers.kula.ai", 0),
    ("jobs.jobvite.com", 1),
    ("app.careerpuck.com", 1),
    ("ats.rippling.com", 0),
];

/// Domains whose first label names the company.
const SUBDOMAIN_SLUG: [&str; 20] = [
    "jobs.personio.de",
    "jobs.personio.com",
    "myworkdayjobs.com",
    "bamboohr.com",
    "talentglade.com",
    "keka.com",
    "ripplehire.com",
    "careers-page.com",
    "avature.net",
    "oraclecloud.com",
    "recruitee.com",
    "teamtailor.com",
    "breezy.hr",
    "workable.com",
    "zohorecruit.com",
    "zohorecruit.in",
    "freshteam.com",
    "darwinbox.in",
    "darwinbox.com",
    "applytojob.com",
];

/// Sites where people apply to other companies' jobs: they say nothing about the employer.
const JOB_BOARDS: [&str; 16] = [
    "linkedin",
    "indeed",
    "naukri",
    "glassdoor",
    "wellfound",
    "angel",
    "monster",
    "foundit",
    "shine",
    "instahyre",
    "hirist",
    "cutshort",
    "ziprecruiter",
    "internshala",
    "ycombinator",
    "workatastartup",
];

/// Hosts that serve forms for anyone.
const FORM_HOSTS: [&str; 6] = [
    "docs.google.com",
    "forms.gle",
    "forms.office.com",
    "typeform.com",
    "tally.so",
    "airtable.com",
];

/// Query parameters that only say where a visitor came from.
const TRACKING: [&str; 8] = [
    "ref",
    "source",
    "src",
    "gh_src",
    "lever-source",
    "lever-origin",
    "trk",
    "refid",
];

const SITE_LANGUAGES: &str =
    "en de fr es pt nl ja zh ko ru pl sv da fi cs tr el he ar hu ro uk th vi";

struct Address {
    scheme: String,
    host: String,
    path: String,
    query: Vec<String>,
    /// A route written in the fragment, as `#/job/1` or `#!/job/1`.
    route: Option<String>,
}

fn parse(link: &str) -> Option<Address> {
    let (scheme, rest) = link.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let route = (fragment.starts_with('/') || fragment.starts_with('!'))
        .then(|| fragment.trim_end_matches('/').to_string());
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (host, tail) = rest.split_at(end);
    // A name and password in the address are no part of the site.
    let host = host.rsplit('@').next().unwrap_or_default();
    let host = host.to_ascii_lowercase();
    let host = host.trim_start_matches("www.").trim_end_matches('.');
    if !host.contains('.') && !host.starts_with("localhost") {
        return None;
    }
    let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
    Some(Address {
        scheme,
        host: host.to_string(),
        path: path.to_string(),
        query: query
            .split('&')
            .filter(|q| !q.is_empty())
            .map(String::from)
            .collect(),
        route,
    })
}

/// Whether what is typed on the page at this address goes over a safe line: https, or this Mac.
pub(crate) fn secure(link: &str) -> bool {
    parse(link).is_some_and(|a| {
        let host = a.host.split(':').next().unwrap_or_default();
        a.scheme == "https" || host == "127.0.0.1" || host == "localhost"
    })
}

/// Whether an address may be the employer's own: no job board, no form service, not Google's.
pub(crate) fn employers(link: &str) -> bool {
    parse(link).is_some_and(|a| {
        let form = FORM_HOSTS
            .iter()
            .any(|f| a.host == *f || a.host.ends_with(&format!(".{f}")));
        !form && !google(link) && !JOB_BOARDS.contains(&registrable(&a.host))
    })
}

const SHORTENERS: [&str; 9] = [
    "bit.ly",
    "lnkd.in",
    "tinyurl.com",
    "t.co",
    "goo.gl",
    "rb.gy",
    "cutt.ly",
    "shorturl.at",
    "ow.ly",
];
/// Parts of a path that ask who is there.
const SIGNING: [&str; 11] = [
    "login", "signin", "sign-in", "sign_in", "log-in", "auth", "sso", "oauth", "register",
    "signup", "sign-up",
];
/// Parts of a path that every job there shares.
const BARE: [&str; 10] = [
    "careers",
    "career",
    "jobs",
    "job",
    "apply",
    "application",
    "openings",
    "portal",
    "home",
    "search",
];

/// Whether an address can say which posting it is: not a sign-in, a short link or a page that
/// is the same for every job.
pub(crate) fn identifies(link: &str) -> bool {
    let Some(a) = parse(&address(link)) else {
        return false;
    };
    let names: Vec<String> = a
        .path
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let name = s.split('.').next().unwrap_or_default();
            name.to_ascii_lowercase()
        })
        .collect();
    if SHORTENERS.contains(&a.host.as_str()) || names.iter().any(|n| SIGNING.contains(&n.as_str()))
    {
        return false;
    }
    let bare = |n: &String| BARE.contains(&n.as_str()) || n == "index" || locale(n);
    !a.query.is_empty() || a.route.is_some() || !names.iter().all(bare)
}

/// Whether a link is one of Google's own pages, where Talaria types no password.
pub(crate) fn google(link: &str) -> bool {
    let host = site(link);
    let host = host.split(':').next().unwrap_or_default();
    host == "google.com" || host.ends_with(".google.com")
}

/// The host of a link, without `www.`.
pub(crate) fn site(link: &str) -> String {
    parse(link).map(|a| a.host).unwrap_or_default()
}

/// The end of a link's path, which names a job before its posting is read.
pub(crate) fn tail(link: &str) -> String {
    parse(link)
        .and_then(|a| {
            let route = a.route.unwrap_or_default();
            let end = |path: &str| {
                path.split('/')
                    .rfind(|s| !s.is_empty() && !s.eq_ignore_ascii_case("apply"))
                    .map(String::from)
            };
            end(&route).or_else(|| end(&a.path))
        })
        .unwrap_or_default()
}

/// Where an account belongs: the host, and on a host many companies share (`SuccessFactors`) the
/// company its address names, as in `career4.successfactors.com?company=acmep`.
pub(crate) fn account_site(link: &str) -> String {
    let host = site(link);
    if !shared(&host) {
        return host;
    }
    let company = link
        .split(['?', '&', '#'])
        .skip(1)
        .find_map(|part| {
            let (name, value) = part.split_once('=')?;
            (name.eq_ignore_ascii_case("company") && !value.is_empty()).then_some(value)
        })
        .map(str::to_lowercase);
    company.map_or(host.clone(), |c| format!("{host}?company={c}"))
}

/// Whether many companies have their accounts on one host.
pub(crate) fn shared(host: &str) -> bool {
    host.contains("successfactors.") || host.contains("sapsf.")
}

/// The links in any text, each once, in the order they stand.
pub(crate) fn links(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || "<>\"'`|".contains(c)) {
        let lower = word.to_ascii_lowercase();
        let Some(start) = lower.find("https://").or_else(|| lower.find("http://")) else {
            continue;
        };
        let link = word[start..].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}']);
        if parse(link).is_some() && !found.iter().any(|f| address(f) == address(link)) {
            found.push(link.to_string());
        }
    }
    found
}

/// The words of `LinkedIn`'s notice before a link that leaves it, which stands in place of the
/// page the link names.
const OUTWARD: &str = "this link will take you to a page that's not on linkedin";

/// Whether an address is `LinkedIn`'s, its short links included.
pub(crate) fn linked_in(link: &str) -> bool {
    let host = site(link);
    host == "lnkd.in" || host == "linkedin.com" || host.ends_with(".linkedin.com")
}

/// Where the page at `address` leads, when it is that notice and names one place outside.
pub(crate) fn onward(address: &str, text: &str) -> Option<String> {
    onward_within(address, text, linked_in)
}

/// [`onward`], told which addresses are the site's own: tests stand a practice page in for it.
pub(crate) fn onward_within(address: &str, text: &str, own: fn(&str) -> bool) -> Option<String> {
    if !own(address) || !squashed(text).contains(OUTWARD) {
        return None;
    }
    let mut outside = links(text).into_iter().filter(|link| !own(link));
    outside.next().filter(|_| outside.next().is_none())
}

/// One space, lower case, and one kind of apostrophe.
fn squashed(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").to_lowercase().replace('’', "'")
}

fn locale(segment: &str) -> bool {
    let (language, region) = segment
        .split_once(['-', '_'])
        .map_or((segment, None), |(l, r)| (l, Some(r)));
    let lower = language.to_ascii_lowercase();
    language.len() == 2
        && SITE_LANGUAGES.split(' ').any(|l| l == lower)
        && region.is_none_or(|r| {
            (r.len() == 2 || r.len() == 4) && r.chars().all(|c| c.is_ascii_alphabetic())
        })
}

/// A posting's own address: no tracking, no leading language and no apply step at the end.
pub(crate) fn address(link: &str) -> String {
    let Some(a) = parse(link) else {
        return link.to_string();
    };
    let mut segments: Vec<&str> = a.path.split('/').filter(|s| !s.is_empty()).collect();
    if segments
        .last()
        .is_some_and(|s| s.eq_ignore_ascii_case("apply") || s.eq_ignore_ascii_case("application"))
    {
        segments.pop();
    }
    let tenant_first = PATH_SLUG.iter().any(|(host, _)| *host == a.host);
    if !tenant_first && segments.len() > 1 && locale(segments[0]) {
        segments.remove(0);
    }
    let mut query: Vec<&str> = a
        .query
        .iter()
        .map(String::as_str)
        .filter(|q| {
            let name = q.split('=').next().unwrap_or_default().to_ascii_lowercase();
            !name.starts_with("utm_") && !TRACKING.contains(&name.as_str())
        })
        .collect();
    query.sort_unstable();
    let mut out = format!("{}://{}/{}", a.scheme, a.host, segments.join("/"));
    if !query.is_empty() {
        out.push('?');
        out.push_str(&query.join("&"));
    }
    if let Some(route) = &a.route {
        out.push('#');
        out.push_str(route);
    }
    out
}

/// A company's name as it is compared: letters and digits only, without what a firm adds to it.
pub(crate) fn company_key(name: &str) -> String {
    let words: Vec<String> = name
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .filter(|w| !["inc", "ltd", "llc", "pvt", "private", "limited", "gmbh"].contains(w))
        .map(String::from)
        .collect();
    words.concat()
}

fn registrable(host: &str) -> &str {
    let labels: Vec<&str> = host.split('.').collect();
    let n = labels.len();
    if n < 2 {
        return host;
    }
    // `example.co.in` is named `example`.
    let at = if n > 2 && ["co", "com", "org", "net"].contains(&labels[n - 2]) {
        n - 3
    } else {
        n - 2
    };
    labels[at]
}

/// The company a link names, when it names one.
pub(crate) fn company_of(link: &str) -> Option<String> {
    let a = parse(link)?;
    let name = registrable(&a.host);
    if JOB_BOARDS.contains(&name)
        || FORM_HOSTS
            .iter()
            .any(|f| a.host == *f || a.host.ends_with(&format!(".{f}")))
    {
        return None;
    }
    let segments: Vec<&str> = a.path.split('/').filter(|s| !s.is_empty()).collect();
    let slug = |s: &str| Some(company_key(s)).filter(|k| !k.is_empty());
    if let Some((_, skip)) = PATH_SLUG.iter().find(|(host, _)| *host == a.host) {
        return segments.get(*skip).and_then(|s| slug(s));
    }
    for suffix in SUBDOMAIN_SLUG {
        if let Some(tenant) = a.host.strip_suffix(&format!(".{suffix}")) {
            return slug(tenant.split('.').next().unwrap_or_default());
        }
    }
    slug(name)
}

/// One side of a comparison of two postings.
#[derive(Debug, Clone, Default)]
pub(crate) struct Id<'a> {
    pub address: &'a str,
    pub title: &'a str,
    /// The company's own number for it.
    pub number: Option<&'a str>,
    pub company: &'a str,
}

fn words(title: &str) -> Vec<String> {
    title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// Whether two titles are one role: the same words, or the shorter wholly inside the longer.
fn same_role(a: &str, b: &str) -> bool {
    let (x, y) = (words(a), words(b));
    let (short, long) = if x.len() <= y.len() { (x, y) } else { (y, x) };
    !short.is_empty()
        && (short == long || short.len() >= 2 && short.iter().all(|w| long.contains(w)))
}

/// The same company and number, or else the same address and the same role.
pub(crate) fn same(a: &Id, b: &Id) -> bool {
    let number = |id: &Id| id.number.unwrap_or_default().trim().to_lowercase();
    let n = number(a);
    if !n.is_empty() && n == number(b) && !a.company.is_empty() && a.company == b.company {
        return true;
    }
    !a.address.is_empty()
        && a.address == b.address
        && (a.title.trim().is_empty() || b.title.trim().is_empty() || same_role(a.title, b.title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_in_short_or_bare_page_names_no_posting() {
        for (link, names) in [
            ("https://careers.umbra.example/roles/backend", true),
            ("https://careers.umbra.example/careers?job=71", true),
            ("https://careers.umbra.example/jobs/71/apply", true),
            ("https://careers.umbra.example/login", false),
            ("https://umbra.example/en-US/careers/job/7/login", false),
            ("https://umbra.example/users/sign_in?next=7", false),
            ("https://careers.umbra.example/", false),
            ("https://careers.umbra.example/careers/apply", false),
            ("https://lnkd.in/dAbc123", false),
            ("https://bit.ly/3xYz", false),
        ] {
            assert_eq!(identifies(link), names, "{link}");
        }
    }

    const NOTICE: &str = "LinkedIn\nThis link will take you to a page that’s not on LinkedIn\n\
        Because this is an external link, we’re unable to verify it for safety.\n\
        https://careers.umbra.example/roles/backend?src=li\nLearn more";

    #[test]
    fn a_notice_of_an_outward_link_names_where_it_goes() {
        let to = Some("https://careers.umbra.example/roles/backend?src=li");
        for (at, text, goes) in [
            ("https://lnkd.in/dAbc123", NOTICE.to_string(), to),
            (
                "https://www.linkedin.com/safety/go?url=x",
                NOTICE.to_string(),
                to,
            ),
            // Its own links are no way out of it.
            (
                "https://lnkd.in/dAbc123",
                format!("{NOTICE}\nhttps://www.linkedin.com/help"),
                to,
            ),
            // Two places, or none.
            (
                "https://lnkd.in/dAbc123",
                format!("{NOTICE}\nhttps://other.example/x"),
                None,
            ),
            (
                "https://lnkd.in/dAbc123",
                NOTICE.replace("https://", ""),
                None,
            ),
            // Any other sort of page, whatever it says.
            (
                "https://careers.initech.example/a",
                NOTICE.to_string(),
                None,
            ),
            ("https://notlinkedin.com/safety", NOTICE.to_string(), None),
            (
                "https://www.linkedin.com/jobs/view/1",
                "We are hiring. Read https://careers.umbra.example/roles/backend".into(),
                None,
            ),
        ] {
            assert_eq!(onward(at, &text).as_deref(), goes, "{at} {text}");
        }
    }

    #[test]
    fn links_are_found_in_any_text() {
        let text = "See https://jobs.example.com/roles/1, and (http://example.org/careers/2).\n\
                    Again https://www.jobs.example.com/roles/1?utm_source=x and no link: example.com";
        assert_eq!(
            links(text),
            [
                "https://jobs.example.com/roles/1",
                "http://example.org/careers/2"
            ]
        );
    }

    #[test]
    fn an_address_drops_what_does_not_name_the_posting() {
        assert_eq!(
            address("https://careers.example.com/en-GB/jobs/7/apply/?utm_medium=a&id=3#top"),
            "https://careers.example.com/jobs/7?id=3"
        );
        assert_eq!(
            address("https://jobs.lever.co/de/abc/application"),
            "https://jobs.lever.co/de/abc"
        );
        assert_eq!(
            address("https://example.com/us/jobs/1"),
            "https://example.com/us/jobs/1"
        );
    }

    #[test]
    fn the_company_is_read_from_the_address() {
        for (link, company) in [
            ("https://boards.greenhouse.io/globex/jobs/1", Some("globex")),
            (
                "https://initech.wd5.myworkdayjobs.com/en/x",
                Some("initech"),
            ),
            ("https://careers.fieldnote.co.in/job/2", Some("fieldnote")),
            ("https://jobs.jobvite.com/careers/umbra", Some("umbra")),
            ("https://www.linkedin.com/jobs/view/1", None),
            ("https://docs.google.com/forms/d/1", None),
        ] {
            assert_eq!(company_of(link).as_deref(), company, "{link}");
        }
    }

    #[test]
    fn two_runs_are_one_posting_by_number_or_by_address_and_role() {
        let id = |address, title, number, company| Id {
            address,
            title,
            number,
            company,
        };
        let a = id("https://a/1", "Backend Engineer", Some("R1"), "globex");
        assert!(same(&a, &id("https://b/2", "x", Some("r1"), "globex")));
        assert!(!same(&a, &id("https://b/2", "x", Some("r1"), "initech")));
        let senior = "Senior Backend Engineer (Python)";
        assert!(same(&a, &id("https://a/1", senior, None, "")));
        assert!(same(&a, &id("https://a/1", "", None, "")));
        assert!(!same(&a, &id("https://a/1", "Designer", None, "")));
        assert!(!same(&a, &id("https://a/2", "Backend Engineer", None, "")));
    }
}
