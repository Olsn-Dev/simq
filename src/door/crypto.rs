//! The locked boxes.
//!
//! A member's password, through Argon2id, becomes an X25519 key pair. The
//! public half goes to the admin in the join request; the admin seals the
//! team key to it, so only the password opens the box and the admin never
//! sees the password. Names and e-mail addresses are sealed with a key made
//! from the team key, so the public door repository shows neither.

use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

use crate::i18n::t;

/// How hard the password is to guess: memory in KiB, passes and lanes.
/// Stored with every box, so that it can be raised later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kdf {
    pub m: u32,
    pub t: u32,
    pub p: u32,
}

impl Kdf {
    /// 64 MiB and three passes: about a second per guess on a laptop, a few
    /// in a browser. Guessing a good password is then out of reach.
    pub const DEFAULT: Kdf = Kdf {
        m: 64 * 1024,
        t: 3,
        p: 1,
    };

    /// Refuses settings that are too weak, or too heavy to be anything but an attack.
    fn check(self) -> Result<Params, String> {
        let sane = (8 * 1024..=1024 * 1024).contains(&self.m)
            && (1..=10).contains(&self.t)
            && (1..=4).contains(&self.p);
        if !sane {
            return Err(t(
                "ogiltiga lösenordsinställningar",
                "invalid password settings",
            )
            .to_string());
        }
        Params::new(self.m, self.t, self.p, Some(32)).map_err(|e| e.to_string())
    }
}

pub fn b64(bytes: &[u8]) -> String {
    B64.encode(bytes)
}

pub fn unb64(text: &str) -> Result<Vec<u8>, String> {
    B64.decode(text.trim())
        .map_err(|_| t("felaktig kodning", "malformed encoding").to_string())
}

fn unb64_32(text: &str) -> Result<[u8; 32], String> {
    unb64(text)?
        .try_into()
        .map_err(|_| t("fel längd", "wrong length").to_string())
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

/// E-mail addresses are compared without case and surrounding space.
pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// A plausible e-mail address: something@something.something, nothing odd.
pub fn valid_email(email: &str) -> bool {
    let email = normalize_email(email);
    let Some((user, domain)) = email.split_once('@') else {
        return false;
    };
    !user.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && email.len() <= 254
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Why a password is too weak, or `None` if it is good enough. Long
/// passphrases of a few words pass; short or common ones do not.
pub fn password_problem(password: &str) -> Option<&'static str> {
    let chars = password.chars().count();
    let kinds = [
        password.chars().any(|c| c.is_lowercase()),
        password.chars().any(|c| c.is_uppercase()),
        password.chars().any(|c| c.is_ascii_digit()),
        password.chars().any(|c| !c.is_alphanumeric()),
    ]
    .iter()
    .filter(|k| **k)
    .count();
    if chars < 12 {
        Some(t(
            "Lösenordet måste ha minst 12 tecken. Tre eller fyra ord fungerar bra.",
            "The password must have at least 12 characters. Three or four words work well.",
        ))
    } else if chars < 16 && kinds < 3 {
        Some(t(
            "Använd minst 16 tecken, eller blanda små och stora bokstäver, siffror och tecken.",
            "Use at least 16 characters, or mix lower and upper case, digits and symbols.",
        ))
    } else if password.chars().all(|c| password.starts_with(c)) {
        Some(t(
            "Lösenordet är för enkelt.",
            "The password is too simple.",
        ))
    } else {
        None
    }
}

/// The file name of a member's box: a hash, so that the public repository
/// does not show who the members are.
pub fn member_id(door: &str, email: &str) -> String {
    let digest = Sha256::new()
        .chain_update(b"simq-door-v1\0")
        .chain_update(door.to_lowercase().as_bytes())
        .chain_update(b"\0")
        .chain_update(normalize_email(email).as_bytes())
        .finalize();
    digest.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// The member's key pair, made from the password. Slow on purpose.
pub fn member_secret(
    password: &str,
    email: &str,
    salt: &[u8],
    kdf: Kdf,
) -> Result<StaticSecret, String> {
    let params = kdf.check()?;
    let mut salted = salt.to_vec();
    salted.extend_from_slice(normalize_email(email).as_bytes());
    let mut seed = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), &salted, &mut seed)
        .map_err(|e| e.to_string())?;
    Ok(StaticSecret::from(seed))
}

pub fn public_of(secret: &StaticSecret) -> String {
    b64(PublicKey::from(secret).as_bytes())
}

/// A secret sealed to one member's public key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sealed {
    /// The sender's one-time public key.
    pub eph: String,
    pub nonce: String,
    pub ct: String,
}

/// Encrypted with a symmetric key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Locked {
    pub nonce: String,
    pub ct: String,
}

fn box_key(shared: &[u8; 32], eph: &[u8; 32], member: &[u8; 32]) -> XChaCha20Poly1305 {
    let mut salt = eph.to_vec();
    salt.extend_from_slice(member);
    let mut key = [0u8; 32];
    // Expanding 32 bytes from a 32-byte secret never fails.
    let _ = Hkdf::<Sha256>::new(Some(&salt), shared).expand(b"simq door box v1", &mut key);
    XChaCha20Poly1305::new(&key.into())
}

/// Seals `secret` so that only the holder of `member_public` can open it.
/// `aad` binds the box to its place (door and member), so it cannot be moved.
pub fn seal(secret: &[u8], member_public: &str, aad: &[u8]) -> Result<Sealed, String> {
    let member = unb64_32(member_public)?;
    let eph_secret = StaticSecret::from(random::<32>());
    let eph = PublicKey::from(&eph_secret);
    let shared = eph_secret.diffie_hellman(&PublicKey::from(member));
    let cipher = box_key(shared.as_bytes(), eph.as_bytes(), &member);
    let nonce = random::<24>();
    let ct = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: secret, aad })
        .map_err(|_| "encryption failed".to_string())?;
    Ok(Sealed {
        eph: b64(eph.as_bytes()),
        nonce: b64(&nonce),
        ct: b64(&ct),
    })
}

/// Opens a box with the member's secret. A wrong password gives an error.
pub fn open(sealed: &Sealed, secret: &StaticSecret, aad: &[u8]) -> Result<Vec<u8>, String> {
    let eph = unb64_32(&sealed.eph)?;
    let member = PublicKey::from(secret);
    let shared = secret.diffie_hellman(&PublicKey::from(eph));
    let cipher = box_key(shared.as_bytes(), &eph, member.as_bytes());
    let nonce: [u8; 24] = unb64(&sealed.nonce)?
        .try_into()
        .map_err(|_| "nonce".to_string())?;
    cipher
        .decrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &unb64(&sealed.ct)?,
                aad,
            },
        )
        .map_err(|_| t("Fel mejl eller lösenord.", "Wrong e-mail or password.").to_string())
}

fn label_cipher(team_token: &str) -> XChaCha20Poly1305 {
    let mut key = [0u8; 32];
    let _ =
        Hkdf::<Sha256>::new(None, team_token.as_bytes()).expand(b"simq door label v1", &mut key);
    XChaCha20Poly1305::new(&key.into())
}

/// Locks text (a member's name and e-mail) with the team key.
pub fn lock(text: &str, team_token: &str, aad: &[u8]) -> Result<Locked, String> {
    let nonce = random::<24>();
    let ct = label_cipher(team_token)
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: text.as_bytes(),
                aad,
            },
        )
        .map_err(|_| "encryption failed".to_string())?;
    Ok(Locked {
        nonce: b64(&nonce),
        ct: b64(&ct),
    })
}

pub fn unlock(locked: &Locked, team_token: &str, aad: &[u8]) -> Result<String, String> {
    let nonce: [u8; 24] = unb64(&locked.nonce)?
        .try_into()
        .map_err(|_| "nonce".to_string())?;
    let bytes = label_cipher(team_token)
        .decrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &unb64(&locked.ct)?,
                aad,
            },
        )
        .map_err(|_| t("kunde inte läsa medlemmen", "could not read the member").to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Light settings so the tests run fast; the format is the same.
    const FAST: Kdf = Kdf {
        m: 8 * 1024,
        t: 1,
        p: 1,
    };

    #[test]
    fn only_the_right_password_opens_the_box() {
        let salt = random::<16>();
        let anna = member_secret("korrekt häst batteri", "Anna@Lag.se", &salt, FAST).unwrap();
        // The same password and e-mail (any case) give the same key pair.
        let again = member_secret("korrekt häst batteri", " anna@lag.se ", &salt, FAST).unwrap();
        assert_eq!(public_of(&anna), public_of(&again));

        let sealed = seal(b"github_pat_hemlig", &public_of(&anna), b"door|id").unwrap();
        assert_eq!(
            open(&sealed, &anna, b"door|id").unwrap(),
            b"github_pat_hemlig"
        );
        // Wrong password, wrong salt, or the box moved elsewhere: no.
        let wrong = member_secret("fel häst batteri", "anna@lag.se", &salt, FAST).unwrap();
        assert!(open(&sealed, &wrong, b"door|id").is_err());
        let other_salt =
            member_secret("korrekt häst batteri", "anna@lag.se", &random::<16>(), FAST).unwrap();
        assert!(open(&sealed, &other_salt, b"door|id").is_err());
        assert!(open(&sealed, &anna, b"door|other").is_err());
        // Each seal looks different, even of the same key.
        assert_ne!(
            seal(b"x", &public_of(&anna), b"a").unwrap(),
            seal(b"x", &public_of(&anna), b"a").unwrap()
        );
    }

    #[test]
    fn labels_need_the_team_key() {
        let locked = lock("Anna <anna@lag.se>", "token-1", b"id").unwrap();
        assert_eq!(
            unlock(&locked, "token-1", b"id").unwrap(),
            "Anna <anna@lag.se>"
        );
        assert!(unlock(&locked, "token-2", b"id").is_err());
        assert!(unlock(&locked, "token-1", b"other").is_err());
    }

    #[test]
    fn ids_hide_the_address_but_are_stable() {
        let id = member_id("Lag/SimQ-Door", "Anna@Lag.se");
        assert_eq!(id, member_id("lag/simq-door", "anna@lag.se"));
        assert_ne!(id, member_id("lag/simq-door", "bo@lag.se"));
        assert_ne!(id, member_id("annat/simq-door", "anna@lag.se"));
        assert_eq!(id.len(), 32);
        assert!(!id.contains("anna"));
    }

    #[test]
    fn emails_and_passwords_are_checked() {
        assert!(valid_email("anna@lag.se"));
        assert!(valid_email(" Anna.Andersson@chalmers.se "));
        for bad in [
            "",
            "anna",
            "anna@",
            "@lag.se",
            "anna@lag",
            "an na@lag.se",
            "anna@.se",
        ] {
            assert!(!valid_email(bad), "{bad}");
        }
        assert!(password_problem("kort").is_some());
        assert!(
            password_problem("fotboll12345").is_some(),
            "12 chars, two kinds"
        );
        assert!(password_problem("aaaaaaaaaaaaaaaaaaaa").is_some());
        assert!(password_problem("korrekt häst batteri").is_none());
        assert!(password_problem("Fotboll-2026!").is_none());
    }

    /// `cargo test --release -- --ignored door_kdf_speed --nocapture`
    #[test]
    #[ignore]
    fn door_kdf_speed() {
        let started = std::time::Instant::now();
        member_secret(
            "korrekt häst batteri",
            "a@b.se",
            &random::<16>(),
            Kdf::DEFAULT,
        )
        .unwrap();
        println!("Argon2id {:?}: {:?}", Kdf::DEFAULT, started.elapsed());
    }

    #[test]
    fn hostile_settings_are_refused() {
        let salt = random::<16>();
        for kdf in [
            Kdf {
                m: 1024,
                t: 1,
                p: 1,
            },
            Kdf {
                m: 4 * 1024 * 1024,
                t: 1,
                p: 1,
            },
            Kdf {
                m: 65536,
                t: 0,
                p: 1,
            },
            Kdf {
                m: 65536,
                t: 100,
                p: 1,
            },
        ] {
            assert!(member_secret("korrekt häst batteri", "a@b.se", &salt, kdf).is_err());
        }
    }
}
