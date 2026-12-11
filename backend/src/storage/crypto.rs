use std::fmt::Write;

use uuid::Uuid;

pub const HASH_ITERATIONS: usize = 10_000;
const HASH_VERSION: &str = "v1";

const H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
    0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Calcula el digest SHA-256 (FIPS 180-4) en Rust puro.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let padded = pad_message(data);
    let mut state = H0;

    for block in padded.as_chunks::<64>().0 {
        let schedule = build_schedule(block);
        compress_block(&mut state, &schedule);
    }

    encode_digest(&state)
}

/// Genera un hash iterado con salt aleatorio en formato `v1$<salt>$<hex>`.
pub fn hash_password(password: &str) -> String {
    let salt = bytes_to_hex(Uuid::new_v4().as_bytes());
    let digest = derive_hash(&salt, password);
    format!("{HASH_VERSION}${salt}${digest}")
}

/// Verifica una contraseña contra un hash `v1$<salt>$<hex>` en tiempo constante.
pub fn verify_password(password: &str, stored: &str) -> bool {
    let mut parts = stored.split('$');
    let (Some(version), Some(salt), Some(expected), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };

    if version != HASH_VERSION || salt.is_empty() || expected.is_empty() {
        return false;
    }

    let actual = derive_hash(salt, password);
    constant_time_eq(actual.as_bytes(), expected.as_bytes())
}

fn derive_hash(salt: &str, password: &str) -> String {
    let mut digest = [0u8; 32];
    let mut buf = Vec::with_capacity(32 + salt.len() + password.len() + 8);

    for round in 0..HASH_ITERATIONS {
        buf.clear();
        buf.extend_from_slice(&digest);
        buf.extend_from_slice(salt.as_bytes());
        buf.extend_from_slice(password.as_bytes());
        buf.extend_from_slice(&(round as u64).to_be_bytes());
        digest = sha256(&buf);
    }

    bytes_to_hex(&digest)
}

fn pad_message(data: &[u8]) -> Vec<u8> {
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);

    while padded.len() % 64 != 56 {
        padded.push(0x00);
    }

    padded.extend_from_slice(&bit_len.to_be_bytes());
    padded
}

fn build_schedule(block: &[u8]) -> [u32; 64] {
    let mut w = [0u32; 64];

    for (i, word) in w[..16].iter_mut().enumerate() {
        let base = i * 4;
        *word = u32::from_be_bytes([
            block[base],
            block[base + 1],
            block[base + 2],
            block[base + 3],
        ]);
    }

    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }

    w
}

fn compress_block(state: &mut [u32; 8], w: &[u32; 64]) {
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;

    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    let delta = [a, b, c, d, e, f, g, h];
    for (slot, addend) in state.iter_mut().zip(delta) {
        *slot = slot.wrapping_add(addend);
    }
}

fn encode_digest(state: &[u32; 8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (idx, word) in state.iter().enumerate() {
        out[idx * 4..(idx + 1) * 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }

    let mut diff = 0u8;
    for (&left, &right) in a.iter().zip(b.iter()) {
        diff |= left ^ right;
    }
    diff == 0
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_abc_vector() {
        let digest = sha256(b"abc");
        assert_eq!(
            bytes_to_hex(&digest),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn verify_password_accepts_valid_and_rejects_invalid_or_corrupt() {
        let stored = hash_password("clave-segura-2026");

        assert!(verify_password("clave-segura-2026", &stored));
        assert!(!verify_password("otra-clave", &stored));
        assert!(!verify_password("clave-segura-2026", ""));
        assert!(!verify_password("clave-segura-2026", "v1$solo-dos"));
        assert!(!verify_password("clave-segura-2026", "v2$salt$hash"));
        assert!(!verify_password("clave-segura-2026", "v1$$hash"));
        assert!(!verify_password("clave-segura-2026", "v1$salt$"));
        assert!(!verify_password("clave-segura-2026", "v1$salt$corrupto"));
    }

    #[test]
    fn hash_password_generates_distinct_salts() {
        let first = hash_password("misma-clave");
        let second = hash_password("misma-clave");

        assert_ne!(first, second);
        let first_parts: Vec<&str> = first.split('$').collect();
        let second_parts: Vec<&str> = second.split('$').collect();
        assert_eq!(first_parts.len(), 3);
        assert_eq!(second_parts.len(), 3);
        assert_eq!(first_parts[1].len(), 32);
        assert_ne!(first_parts[1], second_parts[1]);
        assert!(verify_password("misma-clave", &first));
        assert!(verify_password("misma-clave", &second));
    }
}
