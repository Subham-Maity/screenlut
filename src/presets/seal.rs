//! Encrypts the filters of a release build. `build.rs` uses this file too: it locks the pack with a
//! new key for every build, and the program opens one filter at a time, when it is needed.
//!
//! This keeps the filters out of reach of someone who looks into the file. It can't be perfect: the
//! program has to open them itself, so the key has to be in it as well.

use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

pub const MAGIC: &[u8; 8] = b"SLPACK1\n";
/// 33 x 33 x 33 colours with three 16-bit numbers
pub const TABLE: usize = 33 * 33 * 33 * 6;
const NONCE: usize = 24;
/// The nonce before the data and the seal after it
const EXTRA: usize = NONCE + 16;

/// `place` is part of the seal, so that parts can't be swapped.
pub fn lock(key: &[u8; 32], plain: &[u8], place: u32) -> Vec<u8> {
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let payload = Payload {
        msg: plain,
        aad: &place.to_le_bytes(),
    };
    let locked = XChaCha20Poly1305::new(Key::from_slice(key)).encrypt(&nonce, payload);
    [&nonce[..], &locked.expect("small data")].concat()
}

/// Nothing when a single bit is different. The opened data is wiped after use.
pub fn unlock(key: &[u8; 32], data: &[u8], place: u32) -> Option<Zeroizing<Vec<u8>>> {
    let (nonce, locked) = data.split_at_checked(NONCE)?;
    let payload = Payload {
        msg: locked,
        aad: &place.to_le_bytes(),
    };
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    let plain = cipher.decrypt(XNonce::from_slice(nonce), payload).ok()?;
    Some(Zeroizing::new(plain))
}

/// A plain pack is its magic, the length of the list, the list, and one table per filter.
fn parts(pack: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = pack.strip_prefix(MAGIC)?.split_first_chunk::<4>()?;
    rest.split_at_checked(u32::from_le_bytes(*length) as usize)
        .filter(|(_, tables)| tables.len() % TABLE == 0)
}

/// Every part of a plain pack gets its own lock. No pack stays no pack.
pub fn seal(key: &[u8; 32], pack: &[u8]) -> Option<Vec<u8>> {
    if pack.is_empty() {
        return Some(Vec::new());
    }
    let (list, tables) = parts(pack)?;
    let list = lock(key, list, 0);
    let mut out = (list.len() as u32).to_le_bytes().to_vec();
    out.extend(list);
    for (i, table) in tables.chunks(TABLE).enumerate() {
        out.extend(lock(key, table, i as u32 + 1));
    }
    Some(out)
}

/// The list of a sealed pack, and how many tables come after it.
pub fn open_list(key: &[u8; 32], sealed: &[u8]) -> Option<(Zeroizing<Vec<u8>>, usize)> {
    let (length, rest) = sealed.split_first_chunk::<4>()?;
    let (list, tables) = rest.split_at_checked(u32::from_le_bytes(*length) as usize)?;
    let count = tables.len() / (TABLE + EXTRA);
    (tables.len() == count * (TABLE + EXTRA)).then_some((unlock(key, list, 0)?, count))
}

pub fn open_table(key: &[u8; 32], sealed: &[u8], number: usize) -> Option<Zeroizing<Vec<u8>>> {
    let (length, rest) = sealed.split_first_chunk::<4>()?;
    let tables = rest.get(u32::from_le_bytes(*length) as usize..)?;
    let start = number.checked_mul(TABLE + EXTRA)?;
    let table = tables.get(start..start.checked_add(TABLE + EXTRA)?)?;
    unlock(key, table, number as u32 + 1)
}
