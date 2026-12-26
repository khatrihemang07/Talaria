//! What the QR code for Android holds:
//! `talaria://pair?v=1&s=<0|1>&k=<key>&p=<port>&a=<addr,addr>&t=<secret>`.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::net::identity::PublicKey;

/// A scanned pairing link. It holds the secret, so it has no `Debug`.
pub struct PairLink {
    /// Whether the engine is the Sandbox.
    pub sandbox: bool,
    /// The engine's key.
    pub key: PublicKey,
    /// The app port.
    pub port: u16,
    /// Where to try, each a host or `host:port`.
    pub addresses: Vec<String>,
    /// The one-time secret.
    pub secret: String,
}

const START: &str = "talaria://pair?";

impl PairLink {
    /// The text of the QR code.
    pub fn write(&self) -> String {
        format!(
            "{START}v=1&s={}&k={}&p={}&a={}&t={}",
            u8::from(self.sandbox),
            self.key,
            self.port,
            self.addresses.join(","),
            self.secret
        )
    }

    /// Reads a scanned text; `None` for anything else.
    pub fn read(text: &str) -> Option<Self> {
        let query = text.trim().strip_prefix(START)?;
        let get = |name: &str| {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
        };
        if get("v")? != "1" {
            return None;
        }
        let sandbox = match get("s")? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        let addresses: Vec<String> = get("a")?
            .split(',')
            .filter(|a| !a.is_empty())
            .map(str::to_owned)
            .collect();
        let secret = get("t")?.to_owned();
        if addresses.is_empty() || secret.is_empty() {
            return None;
        }
        Some(Self {
            sandbox,
            key: PublicKey::from_hex(get("k")?)?,
            port: get("p")?.parse().ok().filter(|&p| p > 0)?,
            addresses,
            secret,
        })
    }
}

/// `bytes` as base64url without padding, as secrets and tokens are written.
pub fn base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// A fresh 128-bit secret, or `None` if the system has no randomness.
pub fn secret() -> Option<String> {
    crate::net::random::<16>().map(|b| base64url(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_written_as_the_contract_says_and_read_back() {
        let text = "talaria://pair?v=1&s=1&k=0707070707070707070707070707070707070707070707070707070707070707&p=47421&a=192.168.1.20,mac.local&t=abc-_1";
        let link = PairLink::read(text).unwrap();
        assert!(link.sandbox);
        assert_eq!(link.port, 47421);
        assert_eq!(link.addresses, ["192.168.1.20", "mac.local"]);
        assert_eq!(link.secret, "abc-_1");
        assert_eq!(link.write(), text);
    }

    #[test]
    fn anything_else_is_not_a_link() {
        for bad in [
            "",
            "https://example.com",
            "talaria://pair?v=2&s=0&k=00&p=1&a=x&t=y",
            "talaria://pair?v=1&s=0&k=00&p=1&a=x&t=y",
            "talaria://pair?v=1&s=0&p=1&a=x&t=y",
        ] {
            assert!(PairLink::read(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_secret_is_128_bits_as_base64url_and_they_differ() {
        let (a, b) = (secret().unwrap(), secret().unwrap());
        assert_eq!(a.len(), 22);
        assert_ne!(a, b);
    }
}
