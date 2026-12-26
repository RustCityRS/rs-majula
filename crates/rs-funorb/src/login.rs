//! FunOrb account login, read from the Arcanists Multi client
//! (`class_363` login state machine, `class_64.method_1142` login packet,
//! `class_354.method_2963` RSA and XTEA blocks).
//!
//! FunOrb logs in with the player's RuneScape name and password. The client
//! sends only a lossy 14-byte form of the password ([`rs_db::funorb_form`]), so
//! the check is against the hash of that form that a RuneScape login saves.

use std::sync::Arc;

use num_bigint::{BigInt, Sign};
use rs_crypto::isaac::IsaacPair;
use rs_crypto::rsa::RsaKey;
use rs_crypto::tinykey::TinyKey;
use rs_db::{Db, Passwords, funorb_form_text};

/// The credentials-type byte after `0x0e`: a name (`class_140`, type 2) or an
/// email (`class_16`, type 3), each followed by the 14-byte password form.
pub const BY_NAME: u8 = 2;
pub const BY_EMAIL: u8 = 3;

/// Login packet opcodes: a first login and a reconnect.
pub const LOGIN: u8 = 16;
pub const RECONNECT: u8 = 18;

/// The first byte of the RSA block's plaintext.
const RSA_MAGIC: u8 = 10;

/// Login flag 4 (`class_93.field_776`): the client wants the extra reply block.
const FLAG_EXTRA_BLOCK: u8 = 4;
/// Login flag 0x10: a new display name follows the settings string.
const FLAG_NEW_NAME: u8 = 0x10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Credentials {
    Name { name_hash: u64, form: [u8; 14] },
    Email { email: String, form: [u8; 14] },
}

/// A decrypted login packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginRequest {
    pub reconnect: bool,
    pub version: i32,
    pub flags: u8,
    pub settings: String,
    pub new_display_name: Option<String>,
    pub seeds: [i32; 4],
    pub credentials: Credentials,
}

impl LoginRequest {
    /// The client encodes with its seeds and decodes with them plus 50
    /// (`class_363`, after the OK reply); this is the server's side of that.
    pub fn isaac(&self) -> IsaacPair {
        IsaacPair::from_client_seeds(&self.seeds)
    }
}

/// Reads the login packet body (after the opcode and u16 length).
pub fn parse(
    opcode: u8,
    body: &[u8],
    kind: u8,
    nonce: u64,
    key: &RsaKey,
) -> Result<LoginRequest, &'static str> {
    let mut r = Reader::new(body);
    let version = r.i32()?;
    let _instance = r.u64()?;
    let flags = r.u8()?;
    let settings = r.jstr()?;
    let new_display_name = if flags & FLAG_NEW_NAME != 0 {
        Some(r.jstr2()?)
    } else {
        None
    };
    let rsa_len = r.u16()? as usize;
    let rsa = r.take(rsa_len)?;
    let plain = BigInt::from_bytes_be(Sign::Plus, rsa);
    if plain >= key.n {
        return Err("rsa block out of range");
    }
    let plain = key.decrypt(rsa);
    let mut p = Reader::new(&plain);
    if p.u8()? != RSA_MAGIC {
        return Err("bad rsa block");
    }
    let xtea = [
        p.i32()? as u32,
        p.i32()? as u32,
        p.i32()? as u32,
        p.i32()? as u32,
    ];
    let inner_len = p.u16()? as usize;
    let mut inner = r.rest().to_vec();
    if !inner.len().is_multiple_of(8) || inner.len() < inner_len {
        return Err("bad xtea block");
    }
    TinyKey::decrypt(&mut inner, &xtea).map_err(|_| "bad xtea block")?;
    let mut i = Reader::new(&inner[..inner_len]);
    let seeds = [i.i32()?, i.i32()?, i.i32()?, i.i32()?];
    if ((seeds[2] as u32 as u64) << 32 | seeds[3] as u32 as u64) != nonce {
        return Err("nonce mismatch");
    }
    let _machine = i.take(24)?;
    let _affiliate = i.u16()?;
    let credentials = match kind {
        BY_NAME => {
            let name_hash = i.u64()?;
            Credentials::Name {
                name_hash,
                form: i.form()?,
            }
        }
        BY_EMAIL => {
            let email = i.jstr2()?;
            Credentials::Email {
                email,
                form: i.form()?,
            }
        }
        _ => return Err("unknown credentials type"),
    };
    Ok(LoginRequest {
        reconnect: opcode == RECONNECT,
        version,
        flags,
        settings,
        new_display_name,
        seeds,
        credentials,
    })
}

/// A logged-in account, for the OK reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub name_hash: u64,
    pub display_name: String,
    pub staff_level: u8,
    pub member: bool,
    pub unread_messages: u8,
}

/// Why a login was refused. The message is what the client shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denied {
    BadCredentials,
    NoFunorbPassword,
    Banned,
    EmailLogin,
    Unavailable,
}

impl Denied {
    /// Placeholder wording: FunOrb's own texts and status codes have no
    /// source yet, so these are on the list for Tyler.
    pub fn message(self) -> &'static str {
        match self {
            Denied::BadCredentials => "Invalid username or password.",
            Denied::NoFunorbPassword => {
                "Log in to RuneScape once with this account, then try again."
            }
            Denied::Banned => "Your account has been disabled.",
            Denied::EmailLogin => "Please log in with your RuneScape username.",
            Denied::Unavailable => "The login server is unavailable. Please try again later.",
        }
    }
}

/// The status byte for a refusal. Any value but 0, 1, 7 and 8 makes the client
/// read a message and show it (`class_363`, `field_1794` path); 3 is the code
/// it uses itself when a retry of 7 fails. Which code FunOrb sent for which
/// case has no source.
pub const DENIED: u8 = 3;

/// The reply to the type byte: status 0, then the 8-byte nonce.
pub fn challenge(nonce: u64) -> Vec<u8> {
    let mut out = vec![0];
    out.extend_from_slice(&nonce.to_be_bytes());
    out
}

/// Status 0, then the 1-byte-length payload `class_363` reads after OK.
pub fn ok_reply(account: &Account, flags: u8) -> Vec<u8> {
    let mut p = Vec::new();
    p.extend_from_slice(&account.name_hash.to_be_bytes());
    p.push(account.staff_level);
    p.push(0); // class_130.field_1154: use unknown
    // class_10.field_54: above 0 makes the client a member. Days left in 2011;
    // no expiry here, so 1 for a member.
    p.extend_from_slice(&u16::from(account.member).to_be_bytes());
    p.push(0); // null string (class_149.method_1654 cookie)
    p.push(0); // flags
    if flags & FLAG_EXTRA_BLOCK != 0 {
        p.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0]); // byte, byte, int, u16 count 0
    }
    jstr(&mut p, &account.display_name);
    p.push(account.unread_messages);
    let mut out = vec![0, p.len() as u8];
    out.extend_from_slice(&p);
    out
}

/// A refusal: the status byte, then a 1-byte-length payload with the message.
pub fn denied_reply(why: Denied) -> Vec<u8> {
    let mut p = Vec::new();
    jstr(&mut p, why.message());
    let mut out = vec![DENIED, p.len() as u8];
    out.extend_from_slice(&p);
    out
}

/// CP1252 text ending in a 0 byte (`class_360.method_745`, read by `method_739`).
fn jstr(out: &mut Vec<u8>, s: &str) {
    out.extend(
        s.chars()
            .map(|c| if (c as u32) < 0x100 { c as u8 } else { b'?' }),
    );
    out.push(0);
}

/// Checks a login against the database.
pub struct Login {
    pub key: RsaKey,
    db: Db,
    passwords: Passwords,
}

impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Login")
    }
}

impl Login {
    pub fn new(key: RsaKey, db: Db, passwords: Passwords) -> Self {
        Self { key, db, passwords }
    }

    pub async fn check(self: &Arc<Self>, credentials: &Credentials) -> Result<Account, Denied> {
        let (name_hash, form) = match credentials {
            Credentials::Name { name_hash, form } => (*name_hash, *form),
            Credentials::Email { .. } => return Err(Denied::EmailLogin),
        };
        let account = match self.db.funorb_account(name_hash).await {
            Ok(Some(a)) => a,
            Ok(None) => return Err(Denied::BadCredentials),
            Err(e) => {
                tracing::error!(%e, "funorb: account lookup failed");
                return Err(Denied::Unavailable);
            }
        };
        let Some(hash) = account.funorb_password_hash.clone() else {
            return Err(Denied::NoFunorbPassword);
        };
        let this = self.clone();
        let ok = tokio::task::spawn_blocking(move || {
            this.passwords.verify(&funorb_form_text(&form), &hash)
        })
        .await
        .unwrap_or(false);
        if !ok {
            return Err(Denied::BadCredentials);
        }
        if account.banned {
            return Err(Denied::Banned);
        }
        Ok(Account {
            name_hash,
            display_name: account.display_name,
            staff_level: account.staff_mod_level.clamp(0, 255) as u8,
            member: account.member,
            unread_messages: account.unread_messages.clamp(0, 255) as u8,
        })
    }
}

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], &'static str> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.b.len());
        let end = end.ok_or("short login packet")?;
        let out = &self.b[self.pos..end];
        self.pos = end;
        Ok(out)
    }
    fn rest(&mut self) -> &'a [u8] {
        let out = &self.b[self.pos..];
        self.pos = self.b.len();
        out
    }
    fn u8(&mut self) -> Result<u8, &'static str> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, &'static str> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn i32(&mut self) -> Result<i32, &'static str> {
        let b = self.take(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u64(&mut self) -> Result<u64, &'static str> {
        let b = self.take(8)?;
        Ok(u64::from_be_bytes(
            b.try_into().map_err(|_| "short login packet")?,
        ))
    }
    fn form(&mut self) -> Result<[u8; 14], &'static str> {
        self.take(14)?.try_into().map_err(|_| "short login packet")
    }
    /// Text ending in a 0 byte.
    fn jstr(&mut self) -> Result<String, &'static str> {
        let rest = &self.b[self.pos..];
        let end = rest
            .iter()
            .position(|&c| c == 0)
            .ok_or("unterminated string")?;
        let s = rest[..end].iter().map(|&c| c as char).collect();
        self.pos += end + 1;
        Ok(s)
    }
    /// A 0 byte, then text ending in a 0 byte (`class_360.method_746`).
    fn jstr2(&mut self) -> Result<String, &'static str> {
        if self.u8()? != 0 {
            return Err("bad string");
        }
        self.jstr()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rs_db::funorb_form;

    /// A throwaway 512-bit key, made for these tests only.
    pub(crate) const TEST_KEY: &str = include_str!("../tests/test_key.pem");

    /// XTEA as the client writes it (`class_360.method_730`).
    fn client_xtea(data: &mut [u8], key: &[i32; 4]) {
        for block in data.chunks_mut(8) {
            let mut v0 = i32::from_be_bytes(block[0..4].try_into().unwrap());
            let mut v1 = i32::from_be_bytes(block[4..8].try_into().unwrap());
            let mut sum: i32 = 0;
            for _ in 0..32 {
                v0 = v0.wrapping_add(
                    (key[(sum & 3) as usize].wrapping_add(sum))
                        ^ ((((v1 as u32) >> 5) as i32 ^ (v1 << 4)).wrapping_add(v1)),
                );
                sum = sum.wrapping_add(-1_640_531_527);
                v1 = v1.wrapping_add(
                    (((v0 << 4) ^ ((v0 as u32) >> 5) as i32).wrapping_add(v0))
                        ^ (sum.wrapping_add(key[((sum as u32 >> 11) & 3) as usize])),
                );
            }
            block[0..4].copy_from_slice(&v0.to_be_bytes());
            block[4..8].copy_from_slice(&v1.to_be_bytes());
        }
    }

    /// The login packet as `class_64.method_1142` builds it, by name.
    pub(crate) fn client_packet(key: &RsaKey, nonce: u64, name: u64, password: &str) -> Vec<u8> {
        let xkey = [0x1234_5678, -2, 99, 7];
        let mut inner = Vec::new();
        for s in [11, 22, (nonce >> 32) as i32, nonce as i32] {
            inner.extend_from_slice(&s.to_be_bytes());
        }
        inner.extend_from_slice(&[0; 24]);
        inner.extend_from_slice(&0u16.to_be_bytes());
        inner.extend_from_slice(&name.to_be_bytes());
        inner.extend_from_slice(&funorb_form(password));
        let len = inner.len();
        inner.resize(len.div_ceil(8) * 8, 0);
        client_xtea(&mut inner, &xkey);
        let mut rsa = vec![RSA_MAGIC];
        for k in xkey {
            rsa.extend_from_slice(&k.to_be_bytes());
        }
        rsa.extend_from_slice(&(len as u16).to_be_bytes());
        // Java's BigInteger.toByteArray: signed, so a leading 0 when the top bit is set.
        let (_, mut cipher) = BigInt::from_bytes_be(Sign::Plus, &rsa)
            .modpow(&key.e, &key.n)
            .to_bytes_be();
        if cipher[0] & 0x80 != 0 {
            cipher.insert(0, 0);
        }
        let mut body = Vec::new();
        body.extend_from_slice(&5i32.to_be_bytes());
        body.extend_from_slice(&0u64.to_be_bytes());
        body.push(0);
        body.extend_from_slice(b"\0");
        body.extend_from_slice(&(cipher.len() as u16).to_be_bytes());
        body.extend_from_slice(&cipher);
        body.extend_from_slice(&inner);
        let mut out = vec![LOGIN];
        out.extend_from_slice(&(body.len() as u16).to_be_bytes());
        out.extend_from_slice(&body);
        out
    }

    fn key() -> RsaKey {
        rs_crypto::rsa::parse_rsa_key_from_pem(TEST_KEY).unwrap()
    }

    #[test]
    fn parses_client_packet() {
        let key = key();
        let nonce = 0x0102_0304_f5f6_f7f8;
        let packet = client_packet(&key, nonce, 0xabcdef, "Hunter2!");
        let req = parse(packet[0], &packet[3..], BY_NAME, nonce, &key).unwrap();
        assert_eq!(req.seeds, [11, 22, 0x0102_0304, 0xf5f6_f7f8_u32 as i32]);
        assert_eq!(
            req.credentials,
            Credentials::Name {
                name_hash: 0xabcdef,
                form: funorb_form("hunter2?")
            }
        );
        assert!(!req.reconnect);
    }

    #[test]
    fn wrong_nonce_is_refused() {
        let key = key();
        let packet = client_packet(&key, 5, 1, "pw");
        assert_eq!(
            parse(packet[0], &packet[3..], BY_NAME, 6, &key),
            Err("nonce mismatch")
        );
    }

    #[test]
    fn reply_layouts() {
        let account = Account {
            name_hash: 1,
            display_name: "Zezima".into(),
            staff_level: 0,
            member: true,
            unread_messages: 2,
        };
        let ok = ok_reply(&account, 0);
        assert_eq!(ok[0], 0);
        assert_eq!(ok[1] as usize, ok.len() - 2);
        assert_eq!(&ok[2..10], &1u64.to_be_bytes());
        assert_eq!(&ok[12..14], &[0, 1]);
        assert_eq!(&ok[14..16], &[0, 0]);
        assert_eq!(&ok[16..], b"Zezima\0\x02");
        assert_eq!(ok_reply(&account, FLAG_EXTRA_BLOCK).len(), ok.len() + 8);
        let no = denied_reply(Denied::BadCredentials);
        assert_eq!(no[0], DENIED);
        assert_eq!(&no[2..], b"Invalid username or password.\0");
    }
}
