//! Locking bytes with a password. The whole job is done by the `age` library: its published file format (age-encryption.org/v1), with
//! the key made from the password by scrypt and the contents sealed with ChaCha20-Poly1305. Nothing of our own is mixed in, and a
//! locked file can be read by any `age` program with the password.
//!
//! This knows nothing of viewer files, so that other locked files can use it.

use age::secrecy::SecretString;
use anyhow::{anyhow, Result};
use std::io::{Read, Write};

/// How slow it is to try one password: 2^18 rounds, about a second and 256 MB. The same on every computer, so a file saved on a fast one
/// opens on a slow one.
const WORK: u8 = 18;
/// The slowest file that is tried at all; a file made to hang the app asks for more.
const MOST_WORK: u8 = 20;

/// What every locked file starts with.
pub const START: &[u8] = b"age-encryption.org/v1";

/// The fewest characters of a new password.
pub const LEAST_PASSWORD: usize = 8;

/// Why a file can't be unlocked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockError {
    WrongPassword,
    /// Cut short, or changed since it was saved.
    Damaged,
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            LockError::WrongPassword => "That password doesn't open this file. Check capital letters and spaces, and try again.",
            LockError::Damaged => "This file is damaged or incomplete, so it can't be opened. Ask for a new copy of it.",
        })
    }
}

impl std::error::Error for LockError {}

pub fn is_locked(bytes: &[u8]) -> bool {
    bytes.starts_with(START)
}

/// Locks what is written to it, on its way to `out`: a file of any size goes through without being held in memory. The caller must
/// `finish` it; a file that was not finished counts as cut short.
pub fn lock_into<W: Write>(out: W, password: &str) -> Result<age::stream::StreamWriter<W>> {
    if password.chars().count() < LEAST_PASSWORD {
        return Err(anyhow!("Use a password of at least {LEAST_PASSWORD} characters."));
    }
    let no = |e: String| anyhow!("The file could not be locked with the password: {e}");
    let mut to = age::scrypt::Recipient::new(SecretString::from(password.to_string()));
    to.set_work_factor(WORK);
    let locker = age::Encryptor::with_recipients(std::iter::once(&to as _)).map_err(|e| no(e.to_string()))?;
    locker.wrap_output(out).map_err(|e| no(e.to_string()))
}

/// Unlocks `from` as it is read. Reading fails at the first changed byte, and where the file was cut short.
pub fn unlock_from<R: Read>(from: R, password: &str) -> std::result::Result<age::stream::StreamReader<R>, LockError> {
    let file = age::Decryptor::new(from).map_err(|_| LockError::Damaged)?;
    if !file.is_scrypt() {
        return Err(LockError::Damaged);
    }
    let mut key = age::scrypt::Identity::new(SecretString::from(password.to_string()));
    key.set_max_work_factor(MOST_WORK);
    file.decrypt(std::iter::once(&key as _)).map_err(|e| match e {
        age::DecryptError::DecryptionFailed | age::DecryptError::KeyDecryptionFailed | age::DecryptError::NoMatchingKeys => LockError::WrongPassword,
        _ => LockError::Damaged,
    })
}

/// `plain`, locked with `password`.
pub fn lock(plain: &[u8], password: &str) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(plain.len() + 1024);
    let mut w = lock_into(&mut out, password)?;
    w.write_all(plain).and_then(|_| w.finish()).map_err(|e| anyhow!("The file could not be locked with the password: {e}"))?;
    Ok(out)
}

/// What `lock` was given. Every byte is checked: a file that was changed gives [`LockError::Damaged`], never other contents.
pub fn unlock(locked: &[u8], password: &str) -> std::result::Result<Vec<u8>, LockError> {
    let mut out = Vec::new();
    unlock_from(locked, password)?.read_to_end(&mut out).map_err(|_| LockError::Damaged)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_password_opens_it_and_a_changed_file_never_does() {
        let plain = b"Dhaka 1,200 Cr".repeat(5000);
        let locked = lock(&plain, "correct horse").expect("locked");
        assert!(is_locked(&locked));
        assert!(!locked.windows(5).any(|w| w == b"Dhaka"), "the contents can be read in the file");
        assert_eq!(unlock(&locked, "correct horse").expect("opens"), plain);
        assert_eq!(unlock(&locked, "Correct horse"), Err(LockError::WrongPassword));
        let mut changed = locked.clone();
        let at = changed.len() - 40;
        changed[at] ^= 1;
        assert_eq!(unlock(&changed, "correct horse"), Err(LockError::Damaged));
        assert_eq!(unlock(&locked[..locked.len() - 100], "correct horse"), Err(LockError::Damaged), "cut short");
        assert_eq!(unlock(b"not a file", "correct horse"), Err(LockError::Damaged));
    }

    #[test]
    fn a_short_password_is_refused() {
        assert!(lock(b"x", "1234567").expect_err("short").to_string().contains("8 characters"));
    }
}
