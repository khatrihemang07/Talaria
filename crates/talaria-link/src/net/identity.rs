//! This device's network identity: an Ed25519 key pair whose public half is how the other side
//! recognises it. The private key (PKCS#8) lives in a 0600 file and never leaves the device. The
//! certificate is derived from the key at load time and carries nothing but the key.

use std::fmt;
use std::path::Path;

use rcgen::{CertificateParams, KeyPair, PKCS_ED25519};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

use super::{NetError, files};

/// A raw 32-byte Ed25519 public key: how a device is recognised. Shown and stored as 64 hex
/// characters.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PublicKey([u8; 32]);

impl PublicKey {
    /// The key bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Wraps raw key bytes.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Lowercase hex, 64 characters.
    pub fn to_hex(self) -> String {
        super::hex(&self.0)
    }

    /// Parses [`PublicKey::to_hex`] output.
    pub fn from_hex(text: &str) -> Option<Self> {
        if text.len() != 64 || !text.is_ascii() {
            return None;
        }
        Some(Self(super::unhex(text)?.try_into().ok()?))
    }
}

impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PublicKey({})", &self.to_hex()[..8])
    }
}

impl fmt::Display for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// This device's key, certificate and public key.
pub struct DeviceIdentity {
    pkcs8: Vec<u8>,
    cert: CertificateDer<'static>,
    public: PublicKey,
}

impl DeviceIdentity {
    /// Loads the key from the file at `path`, making and saving a new one if there is none.
    pub fn load_or_create(path: &Path) -> Result<Self, NetError> {
        match std::fs::read(path) {
            Ok(der) => {
                files::tighten(path)?;
                Self::from_pkcs8(der)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let pair = KeyPair::generate_for(&PKCS_ED25519).map_err(key_err)?;
                let der = pair.serialize_der();
                files::write_private(path, &der)?;
                Self::from_pkcs8(der)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// An identity from PKCS#8 bytes (a fresh one for tests, or a stored one).
    pub fn from_pkcs8(der: Vec<u8>) -> Result<Self, NetError> {
        let pair = KeyPair::try_from(der.as_slice()).map_err(key_err)?;
        let public = <[u8; 32]>::try_from(pair.public_key_raw())
            .map_err(|_| NetError::Key("not an Ed25519 key".into()))?;
        let params =
            CertificateParams::new(vec![super::tls::SERVER_NAME.to_owned()]).map_err(key_err)?;
        let cert = params.self_signed(&pair).map_err(key_err)?;
        Ok(Self {
            pkcs8: der,
            cert: cert.der().clone(),
            public: PublicKey(public),
        })
    }

    /// A new identity that is not saved anywhere.
    pub fn generate() -> Result<Self, NetError> {
        let pair = KeyPair::generate_for(&PKCS_ED25519).map_err(key_err)?;
        Self::from_pkcs8(pair.serialize_der())
    }

    /// The public key other devices pin.
    pub fn public_key(&self) -> PublicKey {
        self.public
    }

    pub(super) fn cert_chain(&self) -> Vec<CertificateDer<'static>> {
        vec![self.cert.clone()]
    }

    pub(super) fn private_key(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.pkcs8.clone()))
    }
}

fn key_err(e: impl fmt::Display) -> NetError {
    NetError::Key(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_made_once_kept_private_and_gives_the_same_identity_after() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("link-key.pk8");
        let first = DeviceIdentity::load_or_create(&path).unwrap();
        let again = DeviceIdentity::load_or_create(&path).unwrap();
        assert_eq!(first.public_key(), again.public_key());
        let other = DeviceIdentity::load_or_create(&dir.path().join("other.pk8")).unwrap();
        assert_ne!(other.public_key(), first.public_key());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn a_corrupt_key_file_is_an_error_not_a_silent_new_identity() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("link-key.pk8");
        std::fs::write(&path, b"not a key").unwrap();
        assert!(matches!(
            DeviceIdentity::load_or_create(&path),
            Err(NetError::Key(_))
        ));
    }

    #[test]
    fn public_keys_round_trip_through_hex() {
        let id = DeviceIdentity::generate().unwrap().public_key();
        assert_eq!(PublicKey::from_hex(&id.to_hex()), Some(id));
        assert_eq!(PublicKey::from_hex("zz"), None);
        assert_eq!(PublicKey::from_hex(&"g".repeat(64)), None);
        assert_eq!(PublicKey::from_hex(&"+f".repeat(32)), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_stale_temporary_file_never_decides_the_key_file_mode() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("link-key.pk8");
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, b"left over").unwrap();
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644)).unwrap();
        DeviceIdentity::load_or_create(&path).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn a_key_file_that_was_loosened_is_tightened_on_load() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("link-key.pk8");
        DeviceIdentity::load_or_create(&path).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        DeviceIdentity::load_or_create(&path).unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
