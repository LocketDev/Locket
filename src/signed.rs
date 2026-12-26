//! Whether a download is really ours: its SHA-256 is in a text signed with our Ed25519 key (tools/release.js).
//! Windows 10 can't check that kind by itself, and this is all it takes. It only ever handles public things, so nothing
//! here has to hide how long it takes. The field arithmetic is TweetNaCl's.

const KEY: &str = include_str!("../tools/release.pem");

#[link(name = "bcrypt")]
unsafe extern "system" { fn BCryptHash(kind: usize, key: *const u8, keyed: u32, data: *const u8, n: u32, out: *mut u8, room: u32) -> i32; }

/// 0x41 is SHA-256 and 0x61 is SHA-512, as Windows numbers them.
fn hash<const N: usize>(kind: usize, data: &[u8]) -> Option<[u8; N]> {
    let mut out = [0; N];
    // SAFETY: the lengths are those of the buffers.
    (unsafe { BCryptHash(kind, std::ptr::null(), 0, data.as_ptr(), u32::try_from(data.len()).ok()?, out.as_mut_ptr(), N as u32) } == 0).then_some(out)
}

/// Whether `sums` is signed by us and says these bytes are the file called `name`.
pub fn ours(name: &str, bytes: &[u8], sums: &str, sig: &str) -> bool { check(KEY, name, bytes, sums, sig) }

fn check(pem: &str, name: &str, bytes: &[u8], sums: &str, sig: &str) -> bool {
    let ok = || {
        let key = decode(pem.lines().find(|l| !l.starts_with('-'))?)?;
        // The last 32 bytes are the key; before them it only says which kind it is.
        let key: [u8; 32] = key.get(key.len().checked_sub(32)?..)?.try_into().ok()?;
        let sig: [u8; 64] = decode(sig.trim())?.try_into().ok()?;
        let hex: String = hash::<32>(0x41, bytes)?.iter().map(|b| format!("{b:02x}")).collect();
        Some(sums == format!("{hex}  {name}\n") && verify(&key, sums.as_bytes(), &sig)?)
    };
    ok().unwrap_or(false)
}

fn decode(t: &str) -> Option<Vec<u8>> {
    let (mut out, mut held, mut bits) = (vec![], 0u32, 0);
    for c in t.trim_end_matches('=').bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        (held, bits) = (held << 6 | v as u32, bits + 6);
        if bits >= 8 { bits -= 8; out.push((held >> bits) as u8); }
    }
    Some(out)
}

/// A number modulo 2^255 - 19, sixteen bits at a time.
type F = [i64; 16];
const ONE: F = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const D: F = [0x78a3, 0x1359, 0x4dca, 0x75eb, 0xd8ab, 0x4141, 0x0a4d, 0x0070, 0xe898, 0x7779, 0x4079, 0x8cc7, 0xfe73, 0x2b6f, 0x6cee, 0x5203];
/// The square root of -1.
const I: F = [0xa0b0, 0x4a0e, 0x1b27, 0xc4ee, 0xe478, 0xad2f, 0x1806, 0x2f43, 0xd7a7, 0x3dfb, 0x0099, 0x2b4d, 0xdf0b, 0x4fc1, 0x2480, 0x2b83];

fn carry(o: &mut F) {
    for i in 0..16 {
        o[i] += 1 << 16;
        let c = o[i] >> 16;
        if i < 15 { o[i + 1] += c - 1 } else { o[0] += 38 * (c - 1) }
        o[i] -= c << 16;
    }
}
fn add(a: &F, b: &F) -> F { std::array::from_fn(|i| a[i] + b[i]) }
fn sub(a: &F, b: &F) -> F { std::array::from_fn(|i| a[i] - b[i]) }
fn mul(a: &F, b: &F) -> F {
    let mut t = [0; 31];
    for i in 0..16 { for j in 0..16 { t[i + j] += a[i] * b[j] } }
    let mut o = std::array::from_fn(|i| t[i] + if i < 15 { 38 * t[i + 16] } else { 0 });
    carry(&mut o); carry(&mut o);
    o
}
/// Squares `a` for each step from `from` down to 0, and multiplies it in again except at the steps in `but`.
fn power(a: &F, from: usize, but: &[usize]) -> F { (0..=from).rev().fold(*a, |c, i| { let c = mul(&c, &c); if but.contains(&i) { c } else { mul(&c, a) } }) }
fn invert(a: &F) -> F { power(a, 253, &[2, 4]) }

fn pack(n: &F) -> [u8; 32] {
    let mut t = *n;
    for _ in 0..3 { carry(&mut t) }
    for _ in 0..2 {
        let mut m = [0; 16];
        m[0] = t[0] - 0xffed;
        for i in 1..16 {
            m[i] = t[i] - if i < 15 { 0xffff } else { 0x7fff } - (m[i - 1] >> 16 & 1);
            m[i - 1] &= 0xffff;
        }
        if m[15] >> 16 & 1 == 0 { t = m }
    }
    std::array::from_fn(|i| (t[i / 2] >> (8 * (i % 2))) as u8)
}

/// A point on the curve, as X, Y, Z and T.
type Point = [F; 4];

fn sum(p: &Point, q: &Point) -> Point {
    let a = mul(&sub(&p[1], &p[0]), &sub(&q[1], &q[0]));
    let b = mul(&add(&p[0], &p[1]), &add(&q[0], &q[1]));
    let c = mul(&mul(&p[3], &q[3]), &add(&D, &D));
    let d = mul(&p[2], &q[2]);
    let d = add(&d, &d);
    let (e, f, g, h) = (sub(&b, &a), sub(&d, &c), add(&d, &c), add(&b, &a));
    [mul(&e, &f), mul(&h, &g), mul(&g, &f), mul(&e, &h)]
}
/// `p`, `n` times over; the lowest byte of `n` comes first.
fn times(p: &Point, n: &[u8]) -> Point {
    (0..n.len() * 8).rev().fold([[0; 16], ONE, ONE, [0; 16]], |r, i| { let r = sum(&r, &r); if n[i / 8] >> (i % 8) & 1 == 1 { sum(&r, p) } else { r } })
}
fn squeeze(p: &Point) -> [u8; 32] {
    let z = invert(&p[2]);
    let mut out = pack(&mul(&p[1], &z));
    out[31] ^= (pack(&mul(&p[0], &z))[0] & 1) << 7;
    out
}
fn unsqueeze(b: &[u8; 32]) -> Option<Point> {
    let mut y: F = std::array::from_fn(|i| b[2 * i] as i64 | (b[2 * i + 1] as i64) << 8);
    y[15] &= 0x7fff;
    let yy = mul(&y, &y);
    let (num, den) = (sub(&yy, &ONE), add(&mul(&yy, &D), &ONE));
    let two = mul(&den, &den);
    let three = mul(&two, &den);
    let t = power(&mul(&mul(&mul(&two, &two), &three), &num), 250, &[1]);
    let mut x = mul(&mul(&t, &num), &three);
    let right = |x: &F| pack(&mul(&mul(x, x), &den)) == pack(&num);
    if !right(&x) { x = mul(&x, &I) }
    if !right(&x) { return None }
    if pack(&x)[0] & 1 != b[31] >> 7 { x = sub(&[0; 16], &x) }
    Some([x, y, ONE, mul(&x, &y)])
}

fn verify(key: &[u8; 32], text: &[u8], sig: &[u8; 64]) -> Option<bool> {
    // How many points there are, highest byte first. Without this there'd be a second signature for each text.
    const L: [u8; 32] = [0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x14, 0xde, 0xf9, 0xde, 0xa2, 0xf7, 0x9c, 0xd6, 0x58, 0x12, 0x63, 0x1a, 0x5c, 0xf5, 0xd3, 0xed];
    let (r, s) = sig.split_at(32);
    if !s.iter().rev().lt(L.iter()) { return Some(false) }
    let mut base = [0x66; 32];
    base[0] = 0x58;
    let mut minus = unsqueeze(key)?;
    for i in [0, 3] { minus[i] = sub(&[0; 16], &minus[i]) }
    let h: [u8; 64] = hash(0x61, &[r, key, text].concat())?;
    Some(squeeze(&sum(&times(&unsqueeze(&base)?, s), &times(&minus, &h))) == r)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn hex<const N: usize>(t: &str) -> [u8; N] { std::array::from_fn(|i| u8::from_str_radix(&t[2 * i..2 * i + 2], 16).unwrap()) }

    /// The first three of RFC 8032.
    #[test]
    fn the_standards_own_examples_check_out_and_nothing_near_them() {
        for (key, text, sig) in [
            ("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a", &[][..], "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"),
            ("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c", &[0x72], "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00"),
            ("fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025", &[0xaf, 0x82], "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a"),
        ] {
            let (key, sig) = (hex::<32>(key), hex::<64>(sig));
            assert_eq!(verify(&key, text, &sig), Some(true));
            assert_ne!(verify(&key, b"another", &sig), Some(true));
            for at in [0, 31, 32, 63] { let mut s = sig; s[at] ^= 1; assert_ne!(verify(&key, text, &s), Some(true), "byte {at}"); }
            let mut k = key; k[3] ^= 4;
            assert_ne!(verify(&k, text, &sig), Some(true));
            // The same signature with L added once: equal in the sum, and refused all the same.
            let (mut more, mut over) = (sig, 0);
            for (b, l) in more[32..].iter_mut().zip(hex::<32>("edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010")) { let n = *b as u16 + l as u16 + over; (*b, over) = (n as u8, n >> 8); }
            assert_eq!(verify(&key, text, &more), Some(false));
        }
    }

    /// Made by tools/release.js's own code with a key that was thrown away.
    pub const PEM: &str = "-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEAr4cSbKSkaZFi4pqrloD0axkurD2mM808n+DrtUOjGMw=\n-----END PUBLIC KEY-----";
    pub const SUMS: &str = "aa7f850453441732d6198e485d46f2f2d4dfdbe9804663fb76a8fa368ebb97d0  hexlite.exe\n";
    pub const SIG: &str = "eXcaSkr35Zy4AYFz9pLz2v+THNw0hre+F6kt1IC89L+UAbaeRmiLniJeeCnMraoFHAKdf8/HEbS8IYT4aJKpAw==";

    pub fn theirs(name: &str, bytes: &[u8], sums: &str, sig: &str) -> bool { check(PEM, name, bytes, sums, sig) }

    #[test]
    fn only_the_file_that_was_signed_is_ours() {
        let f = |name, bytes: &[u8], sums, sig| check(PEM, name, bytes, sums, sig);
        assert!(f("hexlite.exe", b"MZ a program", SUMS, SIG));
        assert!(!f("hexlite.exe", b"MZ another", SUMS, SIG) && !f("other.exe", b"MZ a program", SUMS, SIG));
        assert!(!f("hexlite.exe", b"MZ a program", SUMS.trim(), SIG) &&!f("hexlite.exe", b"MZ a program", SUMS, "") && !f("hexlite.exe", b"MZ a program", SUMS, "<html>"));
        assert!(!ours("hexlite.exe", b"MZ a program", SUMS, SIG), "signed, but not with our key");
        let key = decode(KEY.lines().nth(1).unwrap()).unwrap();
        assert!(key.len() == 44 && unsqueeze(key[12..].try_into().unwrap()).is_some(), "the key we ship is a key");
    }
}
