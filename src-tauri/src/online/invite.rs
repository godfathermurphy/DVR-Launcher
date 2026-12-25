use super::adapter::{self, TokenKind};
use crate::share_settings::{base64url, from_base64url};
use serde::Serialize;

pub(crate) const PREFIX: &str = "DVRJ1.";
pub(crate) const MAX_TEXT: usize = 4096;
pub(crate) const SECRET_MAX: usize = 128;
const MAX_BYTES: usize = 2048;
const FORMAT: u8 = 1;
const EXTRAS: u8 = 1;
const MAX_MODS: usize = 40;
const SIXM_ALPHABET: &[u8] = b"0123456789abcdefghjkmnpqrstvwxyz";
const TUNNEL_SUFFIX: &str = ".trycloudflare.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Mode {
    Free,
    Story,
    Any,
}

impl Mode {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Mode::Free => "free",
            Mode::Story => "story",
            Mode::Any => "any",
        }
    }

    fn code(self) -> u8 {
        match self {
            Mode::Free => 1,
            Mode::Story => 2,
            Mode::Any => 3,
        }
    }

    fn from_code(code: u8) -> Option<Mode> {
        [Mode::Free, Mode::Story, Mode::Any]
            .into_iter()
            .find(|m| m.code() == code)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Token {
    Pinned {
        address: String,
        fingerprint: String,
        mode: Mode,
    },
    InviteCode {
        code: String,
    },
    Tunnel {
        name: String,
        password: String,
    },
    Address {
        address: String,
        password: String,
    },
    Lobby {
        code: String,
    },
}

impl Token {
    pub(crate) fn kind_of(&self) -> TokenKind {
        match self {
            Token::Pinned { .. } => TokenKind::Pinned,
            Token::InviteCode { .. } => TokenKind::InviteCode,
            Token::Tunnel { .. } => TokenKind::Tunnel,
            Token::Address { .. } => TokenKind::Address,
            Token::Lobby { .. } => TokenKind::Lobby,
        }
    }

    pub(crate) fn line(&self) -> String {
        match self {
            Token::Pinned {
                address,
                fingerprint,
                ..
            } => format!("join {address} {fingerprint}"),
            Token::InviteCode { code } => format!("connect {code}"),
            Token::Tunnel { name, .. } => format!("https://{name}{TUNNEL_SUFFIX}"),
            Token::Address { address, .. } => address.clone(),
            Token::Lobby { code } => code.clone(),
        }
    }

    pub(crate) fn password(&self) -> Option<&str> {
        match self {
            Token::Tunnel { password, .. } | Token::Address { password, .. } => {
                Some(password.as_str()).filter(|p| !p.is_empty())
            }
            _ => None,
        }
    }

    fn kind(&self) -> u8 {
        match self {
            Token::Pinned { .. } => 1,
            Token::InviteCode { .. } => 2,
            Token::Tunnel { .. } => 3,
            Token::Address { .. } => 4,
            Token::Lobby { .. } => 5,
        }
    }

    fn checked(self) -> Result<Token, Refused> {
        let fine = match &self {
            Token::Pinned {
                address,
                fingerprint,
                ..
            } => address_ok(address) && fingerprint_ok(fingerprint),
            Token::InviteCode { code } => sixm_code(code).as_deref() == Some(code.as_str()),
            Token::Tunnel { name, password } => tunnel_name_ok(name) && password_ok(password),
            Token::Address { address, password } => address_ok(address) && password_ok(password),
            Token::Lobby { code } => lobby_code(code).as_deref() == Some(code.as_str()),
        };
        if fine {
            Ok(self)
        } else {
            Err(Refused::BadToken)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Invite {
    pub game_mod: &'static str,
    pub protocol: String,
    pub version: String,
    pub token: Token,
    pub game: String,
    pub family: String,
    pub host: String,
    pub mods: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Refused {
    TooBig,
    NotInvite,
    Damaged,
    Version,
    UnknownMod,
    BadToken,
    BadField,
}

impl Refused {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Refused::TooBig => "too_big",
            Refused::NotInvite => "not_invite",
            Refused::Damaged => "damaged",
            Refused::Version => "version",
            Refused::UnknownMod => "unknown_mod",
            Refused::BadToken => "bad_token",
            Refused::BadField => "bad_field",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Decoded {
    pub invite: Invite,
    pub skipped: Vec<String>,
}

pub(crate) const FAMILIES: &[&str] = &["", "larp", "vodka", "victory", "darner", "mandy"];

fn family_code(name: &str) -> u8 {
    FAMILIES
        .iter()
        .position(|f| *f == name)
        .map_or(0, |i| i as u8)
}

pub(crate) fn address_ok(text: &str) -> bool {
    if text.len() > 260 {
        return false;
    }
    let Some((host, port)) = text.rsplit_once(':') else {
        return false;
    };
    let port_ok = !port.is_empty()
        && port.len() <= 5
        && port.bytes().all(|b| b.is_ascii_digit())
        && port.parse::<u32>().is_ok_and(|p| (1..=65535).contains(&p));
    let host_ok = if let Some(inner) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        inner.parse::<std::net::Ipv6Addr>().is_ok()
    } else {
        (1..=253).contains(&host.len())
            && host.split('.').all(|label| {
                (1..=63).contains(&label.len())
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
    };
    port_ok && host_ok
}

pub(crate) fn fingerprint_ok(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(crate) fn sixm_code(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_lowercase();
    let body = text.strip_prefix("sixm-")?;
    let parts: Vec<&str> = body.split('-').collect();
    let fine = parts.len() == 3
        && parts
            .iter()
            .all(|p| p.len() == 4 && p.bytes().all(|b| SIXM_ALPHABET.contains(&b)));
    fine.then(|| format!("sixm-{}", parts.join("-")))
}

pub(crate) fn tunnel_name_ok(name: &str) -> bool {
    (1..=63).contains(&name.len())
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub(crate) fn tunnel_from_link(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(at) = rest.find("https://") {
        let after = &rest[at + "https://".len()..];
        let len = after
            .find(|c: char| {
                c.is_whitespace() || matches!(c, '|' | '"' | '\'' | ')' | ']' | '>' | '/' | '<')
            })
            .unwrap_or(after.len());
        if let Some(name) = after[..len].strip_suffix(TUNNEL_SUFFIX) {
            if tunnel_name_ok(name) {
                return Some(name.to_owned());
            }
        }
        rest = after;
    }
    None
}

pub(crate) fn password_ok(text: &str) -> bool {
    text.len() <= 64 && text.trim() == text && text.bytes().all(|b| (0x20..=0x7e).contains(&b))
}

pub(crate) fn lobby_code(text: &str) -> Option<String> {
    let code = text.trim().to_ascii_uppercase();
    (code.len() == 6 && code.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(code)
}

fn plain(text: &str, max: usize) -> bool {
    text.len() <= max
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-'))
}

pub(crate) fn host_name(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| c.is_alphanumeric() || " ._-".contains(*c))
        .take(24)
        .collect();
    let joined = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    for c in joined.chars() {
        if out.len() + c.len_utf8() > 72 {
            break;
        }
        out.push(c);
    }
    out
}

fn known_mod(id: &str) -> bool {
    crate::share_settings::mod_id(id) && crate::dvr_mod_recipes::recipe(id).is_some()
}

struct Writer(Vec<u8>);

impl Writer {
    fn byte(&mut self, b: u8) {
        self.0.push(b);
    }

    fn text(&mut self, text: &str) -> Result<(), String> {
        let len = u8::try_from(text.len()).map_err(|_| "a field is too long".to_string())?;
        self.0.push(len);
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, Refused> {
        let (first, rest) = self.0.split_first().ok_or(Refused::Damaged)?;
        self.0 = rest;
        Ok(*first)
    }

    fn bytes(&mut self, n: usize) -> Result<&[u8], Refused> {
        if self.0.len() < n {
            return Err(Refused::Damaged);
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    fn text(&mut self) -> Result<String, Refused> {
        let len = usize::from(self.byte()?);
        let raw = self.bytes(len)?;
        String::from_utf8(raw.to_vec()).map_err(|_| Refused::BadField)
    }

    fn ascii(&mut self) -> Result<String, Refused> {
        let text = self.text()?;
        if text.is_ascii() {
            Ok(text)
        } else {
            Err(Refused::BadField)
        }
    }
}

fn hex_to_bytes(hex: &str) -> Option<Vec<u8>> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect()
}

fn token_bytes(w: &mut Writer, token: &Token) -> Result<(), String> {
    w.byte(token.kind());
    match token {
        Token::Pinned {
            address,
            fingerprint,
            mode,
        } => {
            w.text(address)?;
            let raw = hex_to_bytes(fingerprint).ok_or("bad fingerprint")?;
            w.0.extend_from_slice(&raw);
            w.byte(mode.code());
        }
        Token::InviteCode { code } => w.text(code.trim_start_matches("sixm-"))?,
        Token::Tunnel { name, password } => {
            w.text(name)?;
            w.text(password)?;
        }
        Token::Address { address, password } => {
            w.text(address)?;
            w.text(password)?;
        }
        Token::Lobby { code } => w.text(code)?,
    }
    Ok(())
}

fn read_token(r: &mut Reader) -> Result<Token, Refused> {
    let token = match r.byte()? {
        1 => {
            let address = r.ascii()?;
            let fingerprint: String = r.bytes(32)?.iter().map(|b| format!("{b:02x}")).collect();
            let mode = Mode::from_code(r.byte()?).ok_or(Refused::BadToken)?;
            Token::Pinned {
                address,
                fingerprint,
                mode,
            }
        }
        2 => Token::InviteCode {
            code: format!("sixm-{}", r.ascii()?),
        },
        3 => Token::Tunnel {
            name: r.ascii()?,
            password: r.ascii()?,
        },
        4 => Token::Address {
            address: r.ascii()?,
            password: r.ascii()?,
        },
        5 => Token::Lobby { code: r.ascii()? },
        _ => return Err(Refused::BadToken),
    };
    token.checked()
}

fn body(invite: &Invite, extras: bool) -> Result<Vec<u8>, String> {
    let adapter = adapter::by_id(invite.game_mod).ok_or("not an online mod DVR knows")?;
    if !adapter.takes(&invite.token) {
        return Err("the join token is not this mod's".into());
    }
    invite
        .token
        .clone()
        .checked()
        .map_err(|_| "the join token is not valid".to_string())?;
    let mut w = Writer(Vec::with_capacity(160));
    w.byte(FORMAT);
    w.byte(if extras { EXTRAS } else { 0 });
    w.byte(adapter.code);
    w.text(&invite.protocol)?;
    w.text(&invite.version)?;
    token_bytes(&mut w, &invite.token)?;
    if extras {
        w.text(&invite.game)?;
        w.byte(family_code(&invite.family));
        w.text(&host_name(&invite.host))?;
        let mods: Vec<&(String, String)> = invite
            .mods
            .iter()
            .filter(|(id, version)| known_mod(id) && plain(version, 32))
            .take(MAX_MODS)
            .collect();
        w.byte(mods.len() as u8);
        for (id, version) in mods {
            w.text(id)?;
            w.text(version)?;
        }
    }
    if w.0.len() > MAX_BYTES {
        return Err("the invite is too big".into());
    }
    Ok(w.0)
}

fn check(bytes: &[u8]) -> String {
    base64url(&blake3::hash(bytes).as_bytes()[..6])
}

fn wrap(bytes: &[u8]) -> String {
    format!("{PREFIX}{}.{}", base64url(bytes), check(bytes))
}

pub(crate) fn encode(invite: &Invite) -> Result<String, String> {
    if !plain(&invite.protocol, 16) || !plain(&invite.version, 32) {
        return Err("the mod's version is not plain text".into());
    }
    Ok(wrap(&body(invite, true)?))
}

pub(crate) fn secret(invite: &Invite) -> Option<String> {
    let text = wrap(&body(invite, false).ok()?);
    (text.len() <= SECRET_MAX).then_some(text)
}

fn token_text(text: &str) -> Result<&str, Refused> {
    for (at, _) in text.match_indices("DVRJ") {
        let rest = &text[at + 4..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || digits > 3 || rest.as_bytes().get(digits) != Some(&b'.') {
            continue;
        }
        if &rest[..digits] != "1" {
            return Err(Refused::Version);
        }
        let body = &rest[digits + 1..];
        let len = body
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            .count();
        return Ok(&body[..len]);
    }
    Err(Refused::NotInvite)
}

pub(crate) fn decode(text: &str) -> Result<Decoded, Refused> {
    if text.len() > MAX_TEXT {
        return Err(Refused::TooBig);
    }
    let token = token_text(text)?;
    let (payload, sum) = token.rsplit_once('.').ok_or(Refused::Damaged)?;
    if payload.is_empty() || payload.contains('.') || payload.len() > MAX_BYTES * 4 / 3 + 4 {
        return Err(Refused::Damaged);
    }
    let bytes = from_base64url(payload).ok_or(Refused::Damaged)?;
    if bytes.len() > MAX_BYTES {
        return Err(Refused::TooBig);
    }
    if check(&bytes) != sum {
        return Err(Refused::Damaged);
    }
    read(&bytes)
}

fn read(bytes: &[u8]) -> Result<Decoded, Refused> {
    let mut r = Reader(bytes);
    if r.byte()? != FORMAT {
        return Err(Refused::Version);
    }
    let flags = r.byte()?;
    if flags & !EXTRAS != 0 {
        return Err(Refused::Damaged);
    }
    let adapter = adapter::by_code(r.byte()?).ok_or(Refused::UnknownMod)?;
    let protocol = r.ascii()?;
    let version = r.ascii()?;
    if !plain(&protocol, 16) || !plain(&version, 32) {
        return Err(Refused::BadField);
    }
    let token = read_token(&mut r)?;
    if !adapter.takes(&token) {
        return Err(Refused::BadToken);
    }
    let mut invite = Invite {
        game_mod: adapter.id,
        protocol,
        version,
        token,
        game: String::new(),
        family: String::new(),
        host: String::new(),
        mods: Vec::new(),
    };
    let mut skipped = Vec::new();
    if flags & EXTRAS != 0 {
        let game = r.ascii()?;
        if !game.is_empty() {
            invite.game = super::clean_build(&game).ok_or(Refused::BadField)?;
        }
        invite.family = FAMILIES
            .get(usize::from(r.byte()?))
            .ok_or(Refused::BadField)?
            .to_string();
        let host = r.text()?;
        if host_name(&host) != host {
            return Err(Refused::BadField);
        }
        invite.host = host;
        let count = usize::from(r.byte()?);
        if count > MAX_MODS {
            return Err(Refused::BadField);
        }
        for _ in 0..count {
            let id = r.ascii()?;
            let version = r.ascii()?;
            if !plain(&version, 32) || !crate::share_settings::mod_id(&id) {
                return Err(Refused::BadField);
            }
            if !known_mod(&id) {
                skipped.push(id);
                continue;
            }
            if !invite.mods.iter().any(|(have, _)| *have == id) {
                invite.mods.push((id, version));
            }
        }
    }
    if !r.0.is_empty() {
        return Err(Refused::Damaged);
    }
    Ok(Decoded { invite, skipped })
}

fn bare(game_mod: &'static str, token: Token) -> Decoded {
    Decoded {
        invite: Invite {
            game_mod,
            protocol: String::new(),
            version: String::new(),
            token,
            game: String::new(),
            family: String::new(),
            host: String::new(),
            mods: Vec::new(),
        },
        skipped: Vec::new(),
    }
}

fn sixm_link(text: &str) -> Option<Token> {
    let at = text.find("sixm://join/")?;
    let rest = &text[at + "sixm://join/".len()..];
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let (addr, query) = rest[..end].split_once('?')?;
    let addr = addr
        .trim_end_matches('/')
        .replace("%3A", ":")
        .replace("%3a", ":");
    let fp = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("fp="))?
        .to_ascii_lowercase();
    Token::Pinned {
        address: addr,
        fingerprint: fp,
        mode: Mode::Any,
    }
    .checked()
    .ok()
}

pub(crate) fn parse_any(text: &str) -> Result<Decoded, Refused> {
    if text.len() > MAX_TEXT {
        return Err(Refused::TooBig);
    }
    match decode(text) {
        Err(Refused::NotInvite) => {}
        other => return other,
    }
    if let Some(token) = sixm_link(text) {
        return Ok(bare("sixm", token));
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    if let Some(code) = words.iter().find_map(|w| sixm_code(w)) {
        return Ok(bare("sixm", Token::InviteCode { code }));
    }
    if let Some(name) = tunnel_from_link(text) {
        return Ok(bare(
            "viceLink",
            Token::Tunnel {
                name,
                password: String::new(),
            },
        ));
    }
    if let [word] = words.as_slice() {
        if let Some(code) = lobby_code(word) {
            return Ok(bare("keroseneMulti", Token::Lobby { code }));
        }
    }
    Err(Refused::NotInvite)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp() -> String {
        "ab".repeat(32)
    }

    fn sample(token: Token, game_mod: &'static str) -> Invite {
        Invite {
            game_mod,
            protocol: "p11".into(),
            version: "p11.199".into(),
            token,
            game: "1.0.2.1".into(),
            family: "larp".into(),
            host: "Abu Fahad".into(),
            mods: vec![
                ("sixm".into(), "p11.199".into()),
                ("vise".into(), "0.6.2".into()),
            ],
        }
    }

    #[test]
    fn every_token_goes_there_and_back() {
        let tokens = [
            (
                "sixm",
                Token::Pinned {
                    address: "203.0.113.10:30120".into(),
                    fingerprint: fp(),
                    mode: Mode::Free,
                },
            ),
            (
                "sixm",
                Token::InviteCode {
                    code: "sixm-0a1b-2c3d-4e5f".into(),
                },
            ),
            (
                "viceLink",
                Token::Tunnel {
                    name: "ready-apple-big-tree".into(),
                    password: "night run".into(),
                },
            ),
            (
                "viceLink",
                Token::Address {
                    address: "play.example.com:27460".into(),
                    password: String::new(),
                },
            ),
            (
                "keroseneMulti",
                Token::Lobby {
                    code: "ABC234".into(),
                },
            ),
        ];
        for (m, token) in tokens {
            let invite = sample(token, m);
            let text = encode(&invite).unwrap();
            assert!(text.starts_with(PREFIX), "{text}");
            let back = decode(&format!("join me: {text} thanks")).unwrap();
            assert_eq!(back.invite, invite);
            assert!(back.skipped.is_empty());
            let secret = secret(&invite).unwrap();
            assert!(secret.len() <= SECRET_MAX, "{} {secret}", secret.len());
            let core = decode(&secret).unwrap().invite;
            assert_eq!(core.token, invite.token);
            assert_eq!(core.version, invite.version);
            assert!(core.mods.is_empty() && core.host.is_empty() && core.game.is_empty());
        }
    }

    #[test]
    fn a_changed_byte_or_a_wrong_check_is_refused() {
        let text = encode(&sample(
            Token::Lobby {
                code: "ABC234".into(),
            },
            "keroseneMulti",
        ))
        .unwrap();
        let (payload, sum) = text[PREFIX.len()..].rsplit_once('.').unwrap();
        let mut bytes = from_base64url(payload).unwrap();
        bytes[5] ^= 1;
        let forged = format!("{PREFIX}{}.{sum}", base64url(&bytes));
        assert_eq!(decode(&forged), Err(Refused::Damaged));
        bytes[2] = 99;
        let resummed = format!("{PREFIX}{}.{}", base64url(&bytes), check(&bytes));
        assert_eq!(decode(&resummed), Err(Refused::UnknownMod));
        assert_eq!(decode("DVRJ2.abc.def"), Err(Refused::Version));
        assert_eq!(decode("hello"), Err(Refused::NotInvite));
        assert_eq!(decode(&"x".repeat(MAX_TEXT + 1)), Err(Refused::TooBig));
        assert_eq!(decode("DVRJ1.!!!.aaaa"), Err(Refused::Damaged));
    }

    fn sealed(bytes: &[u8]) -> String {
        format!("{PREFIX}{}.{}", base64url(bytes), check(bytes))
    }

    #[test]
    fn strict_fields_refuse_paths_urls_and_strangers() {
        let mut bad_mod = vec![FORMAT, 0, 9];
        bad_mod.extend([3, b'p', b'1', b'1', 0, 2, 4]);
        bad_mod.extend(b"abcd");
        assert_eq!(decode(&sealed(&bad_mod)), Err(Refused::UnknownMod));
        let token = |kind: u8, fields: &[&[u8]]| {
            let mut out = vec![FORMAT, 0, 2, 1, b'7', 1, b'1', kind];
            for f in fields {
                out.push(f.len() as u8);
                out.extend_from_slice(f);
            }
            out
        };
        for name in [
            &b"evil.example.com/x"[..],
            b"C:\\Users\\x",
            b"-start",
            b"UPPER",
            b"",
        ] {
            assert_eq!(
                decode(&sealed(&token(3, &[name, b""]))),
                Err(Refused::BadToken),
                "{}",
                String::from_utf8_lossy(name)
            );
        }
        for address in [
            &b"http://x.com:80"[..],
            b"x.com",
            b"x.com:0",
            b"x.com:70000",
            b"../a:1",
            b"a b:1",
        ] {
            assert_eq!(
                decode(&sealed(&token(4, &[address, b""]))),
                Err(Refused::BadToken),
                "{}",
                String::from_utf8_lossy(address)
            );
        }
        let mut wrong_kind = vec![FORMAT, 0, 1, 3, b'p', b'1', b'1', 0, 5, 6];
        wrong_kind.extend(b"ABC234");
        assert_eq!(decode(&sealed(&wrong_kind)), Err(Refused::BadToken));
        let mut trailing = token(5, &[b"ABC234"]);
        trailing[2] = 3;
        trailing.push(0);
        assert_eq!(decode(&sealed(&trailing)), Err(Refused::Damaged));
        assert!(encode(&Invite {
            version: "1/../2".into(),
            ..sample(
                Token::Lobby {
                    code: "ABC234".into()
                },
                "keroseneMulti"
            )
        })
        .is_err());
        assert!(encode(&sample(
            Token::Lobby {
                code: "ABC234".into()
            },
            "sixm"
        ))
        .is_err());
    }

    #[test]
    fn unknown_mods_in_the_list_are_left_out_and_named() {
        let invite = sample(
            Token::InviteCode {
                code: "sixm-0a1b-2c3d-4e5f".into(),
            },
            "sixm",
        );
        let mut bytes = body(&invite, true).unwrap();
        let count_at = bytes.len() - (1 + 4 + 1 + 7 + 1 + 4 + 1 + 5) - 1;
        assert_eq!(bytes[count_at], 2);
        bytes[count_at] = 3;
        bytes.extend([7]);
        bytes.extend(b"madeUp1");
        bytes.extend([1, b'1']);
        let back = decode(&sealed(&bytes)).unwrap();
        assert_eq!(back.skipped, ["madeUp1"]);
        assert_eq!(back.invite.mods.len(), 2);
    }

    #[test]
    fn plain_mod_tokens_are_read_too() {
        let link = format!(
            "sixm://join/203.0.113.10%3A30120?fp={}",
            fp().to_uppercase()
        );
        let sixm = parse_any(&link).unwrap().invite;
        assert_eq!(
            sixm.token,
            Token::Pinned {
                address: "203.0.113.10:30120".into(),
                fingerprint: fp(),
                mode: Mode::Any
            }
        );
        let code = parse_any("connect SIXM-0A1B-2C3D-4E5F").unwrap().invite;
        assert_eq!(
            code.token,
            Token::InviteCode {
                code: "sixm-0a1b-2c3d-4e5f".into()
            }
        );
        let vice = parse_any(
            "[server] Friends join at https://ready-apple.trycloudflare.com (public IP hidden)",
        )
        .unwrap()
        .invite;
        assert_eq!(vice.token.line(), "https://ready-apple.trycloudflare.com");
        assert!(tunnel_from_link("https://evil.com/x.trycloudflare.com").is_none());
        assert!(tunnel_from_link("https://a.trycloudflare.com.evil.com").is_none());
        let lobby = parse_any(" abc234 ").unwrap().invite;
        assert_eq!(lobby.game_mod, "keroseneMulti");
        assert_eq!(parse_any("hello there"), Err(Refused::NotInvite));
        assert_eq!(parse_any("sixm-0a1b-2c3d-4e5u"), Err(Refused::NotInvite));
    }

    #[test]
    fn a_long_host_name_is_cut_and_odd_signs_dropped() {
        assert_eq!(host_name("  Abu   <b>Fahad</b>  "), "Abu bFahadb");
        assert_eq!(host_name(&"x".repeat(50)).len(), 24);
        assert_eq!(host_name("ابو فهد"), "ابو فهد");
    }
}
