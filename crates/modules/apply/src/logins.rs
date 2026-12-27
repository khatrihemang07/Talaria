//! `logins.json`: every password Talaria holds. Owner-only and written whole.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::posting::{self, company_key};

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Signup {
    pub email: String,
    pub password: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Saved {
    pub id: String,
    pub site: String,
    pub company: Option<String>,
    pub username: String,
    pub password: Option<String>,
    pub google: bool,
}

/// The sign-ins and the address and password new accounts are made with.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Sheet {
    pub sign_up: Option<Signup>,
    pub logins: Vec<Saved>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Vault {
    #[serde(flatten)]
    pub sheet: Sheet,
    /// What an undo would put back, by its number, with the last id given by then. Secrets stay
    /// in this file.
    pub kept: BTreeMap<i64, (Sheet, u64)>,
    pub next: u64,
}

const NAME: &str = "logins.json";

/// Writes a secret file only its owner can read, whole or not at all.
pub(crate) fn write_private(path: &Path, text: &[u8]) -> io::Result<()> {
    let new = path.with_extension("new");
    let _ = fs::remove_file(&new);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&new)?;
    file.write_all(text)?;
    file.sync_all()?;
    fs::rename(&new, path)
}

impl Vault {
    pub fn load(dir: &Path) -> io::Result<Self> {
        match fs::read(dir.join(NAME)) {
            // An unreadable file is never written over.
            Ok(text) => serde_json::from_slice(&text)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "not the sign-ins")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    pub fn store(&self, dir: &Path) -> io::Result<()> {
        write_private(&dir.join(NAME), &serde_json::to_vec_pretty(self)?)
    }

    /// The sign-in for a site: one of the very host first, then the company's own, then the
    /// longest that holds it, and of equals the one kept last, which is what worked last. On a
    /// host companies share, only the account of the very same company.
    pub fn find(&self, host: &str, company: &str) -> Option<&Saved> {
        let ours = company_key(company);
        self.sheet
            .logins
            .iter()
            .filter(|l| {
                let site = l.site.to_lowercase();
                let site = site.trim_start_matches("www.");
                if posting::shared(host) {
                    return host == site;
                }
                host == site || host.ends_with(&format!(".{site}"))
            })
            .filter(|l| l.company.as_deref().is_none_or(|c| company_key(c) == ours))
            .max_by_key(|l| {
                let site = l.site.to_lowercase();
                let site = site.trim_start_matches("www.");
                (site == host, l.company.is_some(), site.len())
            })
    }

    /// Puts an earlier sheet back, keeping the sign-ins made since `last`.
    pub fn put_back(&mut self, mut earlier: Sheet, last: u64) {
        let made_since = |l: &Saved| {
            l.id.trim_start_matches('l')
                .parse::<u64>()
                .is_ok_and(|n| n > last)
        };
        earlier
            .logins
            .extend(self.sheet.logins.drain(..).filter(made_since));
        self.sheet = earlier;
    }

    pub fn add(&mut self, mut login: Saved) {
        self.next += 1;
        login.id = format!("l{}", self.next);
        self.sheet.logins.push(login);
    }

    /// Keeps that `host` was signed in to with Google. A password saved for it stays.
    pub fn google_login(&mut self, host: &str, company: &str) {
        let company = (!company.is_empty()).then(|| company.to_string());
        let held = self.sheet.logins.iter().position(|l| {
            l.google
                && l.site == host
                && l.company.as_deref().map(company_key) == company.as_deref().map(company_key)
        });
        if let Some(at) = held {
            let login = self.sheet.logins.remove(at);
            self.sheet.logins.push(login);
            return;
        }
        let username = self.sheet.sign_up.as_ref().map(|s| s.email.clone());
        self.add(Saved {
            id: String::new(),
            site: host.into(),
            company,
            username: username.unwrap_or_default(),
            password: None,
            google: true,
        });
    }

    /// The sign-in for a new account on `host`, with a password of at least `length`, added here.
    /// Where the page has a Google button (`google`) and that is how the site is signed in to,
    /// none is made: that sign-in is given back.
    pub fn new_login(
        &mut self,
        host: &str,
        company: &str,
        length: usize,
        google: bool,
    ) -> Result<Saved, String> {
        if let Some(login) = self.find(host, company).filter(|l| google && l.google) {
            return Ok(login.clone());
        }
        let Some(signup) = self.sheet.sign_up.clone() else {
            return Err("There is no address and password for new accounts.".into());
        };
        let password = lengthened(&signup.password, length)?;
        // A site that asked for more gets the same entry with the longer password.
        if let Some(login) = self
            .sheet
            .logins
            .iter_mut()
            .find(|l| l.site == host && l.username == signup.email && !l.google)
        {
            if login.password.as_ref().is_none_or(|p| p.len() < length) {
                login.password = Some(password);
            }
            return Ok(login.clone());
        }
        let company = (!company.is_empty()).then(|| company.to_string());
        self.add(Saved {
            id: String::new(),
            site: host.into(),
            company,
            username: signup.email,
            password: Some(password),
            google: false,
        });
        self.sheet
            .logins
            .last()
            .cloned()
            .ok_or_else(|| "The sign-in could not be kept.".into())
    }
}

/// The longest password made: no site's form asks for more.
const LONGEST: usize = 64;

/// The default password when it is long enough; else its first three characters are put in again
/// before the `@`, as often as it takes. The reasons never hold the password.
pub(crate) fn lengthened(password: &str, length: usize) -> Result<String, String> {
    let count = password.chars().count();
    if count >= length {
        return Ok(password.into());
    }
    let first: String = password.chars().take(3).collect();
    let at = password.find('@').filter(|at| *at > 0 && length <= LONGEST);
    let at = at.ok_or_else(|| {
        format!(
            "The site asks for {length} characters and the default password cannot be made \
             that long."
        )
    })?;
    let times = (length - count).div_ceil(first.chars().count());
    let (before, after) = password.split_at(at);
    Ok(format!("{before}{}{after}", first.repeat(times)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn companies_that_share_a_host_keep_their_own_accounts() {
        let mut vault = Vault::default();
        for (site, password) in [
            ("career4.successfactors.example?company=acmep", "one"),
            ("career4.successfactors.example?company=globexp", "two"),
            ("jobs.initech.example", "three"),
        ] {
            vault.add(Saved {
                id: String::new(),
                site: site.into(),
                company: None,
                username: "sam@example.com".into(),
                password: Some(password.into()),
                google: false,
            });
        }
        let found = |link: &str| {
            let site = posting::account_site(link);
            vault.find(&site, "").and_then(|l| l.password.clone())
        };
        let host = "https://career4.successfactors.example";
        assert_eq!(
            found(&format!("{host}/careers?company=GlobexP&lang=en")).as_deref(),
            Some("two")
        );
        assert_eq!(
            found(&format!("{host}/login?lang=en&company=acmeP#top")).as_deref(),
            Some("one")
        );
        assert_eq!(found(&format!("{host}/careers?company=other")), None);
        assert_eq!(found(&format!("{host}/careers")), None);
        assert_eq!(
            found("https://eu.jobs.initech.example/apply?company=x").as_deref(),
            Some("three")
        );
    }

    #[test]
    fn the_very_host_comes_first_then_the_companys_own_then_the_longest_site() {
        let mut vault = Vault::default();
        for (site, company, username) in [
            ("globex.example", Some("Globex"), "parent-companys"),
            ("eu.jobs.globex.example", None, "exact"),
            ("jobs.globex.example", None, "parent-longer"),
        ] {
            vault.add(Saved {
                id: String::new(),
                site: site.into(),
                company: company.map(Into::into),
                username: username.into(),
                password: Some("p".into()),
                google: false,
            });
        }
        let found =
            |host: &str, company: &str| vault.find(host, company).map(|l| l.username.clone());
        let exact = found("eu.jobs.globex.example", "Globex");
        assert_eq!(exact.as_deref(), Some("exact"));
        let below = found("us.jobs.globex.example", "Globex");
        assert_eq!(below.as_deref(), Some("parent-companys"));
        let other = found("us.jobs.globex.example", "Initech");
        assert_eq!(other.as_deref(), Some("parent-longer"));
    }

    #[test]
    fn a_short_default_password_is_lengthened_and_the_reason_holds_none_of_it() {
        assert_eq!(lengthened("abcX@123456", 11).as_deref(), Ok("abcX@123456"));
        assert_eq!(
            lengthened("abcX@123456", 12).as_deref(),
            Ok("abcXabc@123456")
        );
        assert_eq!(
            lengthened("abcX@123456", 14).as_deref(),
            Ok("abcXabc@123456")
        );
        // As often as it takes.
        assert_eq!(
            lengthened("abcX@123456", 15).as_deref(),
            Ok("abcXabcabc@123456")
        );
        for (password, length) in [("abcX@123456", 65), ("abcX123456", 12)] {
            let reason = lengthened(password, length).err().unwrap_or_default();
            assert!(!reason.is_empty() && !reason.contains("abc"), "{reason}");
        }
    }

    #[test]
    fn the_file_is_owner_only_and_a_new_account_is_kept_before_use() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut vault = Vault::default();
        vault.sheet.sign_up = Some(Signup {
            email: "sam@example.com".into(),
            password: "abcX@123456".into(),
        });
        let first = vault.new_login("jobs.example.com", "Globex", 8, false);
        let again = vault.new_login("jobs.example.com", "Globex", 13, false);
        assert_eq!(
            first.map(|l| l.id),
            again.as_ref().map(|l| l.id.clone()).map_err(Clone::clone)
        );
        assert_eq!(
            again.ok().and_then(|l| l.password).as_deref(),
            Some("abcXabc@123456")
        );
        vault.store(dir.path())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.path().join(NAME))?.permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let read = Vault::load(dir.path())?;
        assert!(read.find("jobs.example.com", "globex").is_some());
        assert!(read.find("jobs.example.com", "Initech").is_none());
        Ok(())
    }
}
