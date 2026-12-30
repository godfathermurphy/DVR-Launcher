use crate::car_notes::{CarNote, MAX_CARS};
use crate::share_settings::{
    blocked, clean_key, clean_text, mod_id, mod_source, mod_version, port_name, shown, tune_key,
    Decoded, Group, ModNote, Refused, Shared, Skip, Why, FAMILIES, GOALS, LAUNCHERS, MAX_CODE,
    MAX_LINES, MAX_MODS, MAX_SKIPPED, TIERS, VENDORS,
};
use std::sync::OnceLock;

pub(crate) const PREFIX: &str = "DVR2.";
const NAME: &str = "DVR2";
const SYMBOLS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const CHECK: usize = 4;
const LEAST: usize = CHECK + 2;
const POLY: u32 = 0x16_791b;
const MAX_TEXT: usize = 255;
const MAX_CHUNKS: usize = 96;
const SHARE: u32 = 512;
const RARE: u32 = 24;
const HEAT: u32 = 24;
const HEAT_MOST: u32 = 192;
const END: usize = 256;
const INK: u32 = 6;

struct PortRow {
    name: &'static str,
    family: &'static str,
    launcher: &'static str,
    weight: u32,
}

struct Row {
    since: u32,
    group: Group,
    ports: &'static str,
    change: u32,
    key: &'static str,
    stay: &'static str,
    values: Vec<&'static str>,
    weights: Vec<u32>,
}

struct ModRow {
    id: &'static str,
    source: &'static str,
    weight: u32,
}

#[derive(Default)]
struct Dictionary {
    rev: u32,
    ports: Vec<PortRow>,
    rows: Vec<Row>,
    mods: Vec<ModRow>,
}

fn row(rev: u32, line: &'static str) -> Option<Row> {
    let mut parts = line.split('|');
    let group = Group::named(parts.next()?)?;
    let ports = parts.next()?;
    let change = parts.next()?.parse().ok()?;
    let key = parts.next()?;
    let stay = parts.next()?;
    let (values, mut weights): (Vec<&'static str>, Vec<u32>) = parts
        .map(|value| match value.rsplit_once(':') {
            Some((name, weight)) => (name, weight.parse().unwrap_or(1)),
            None => (value, 1),
        })
        .unzip();
    weights.push(1);
    Some(Row {
        since: rev,
        group,
        ports,
        change,
        key,
        stay,
        values,
        weights,
    })
}

fn dictionary() -> &'static Dictionary {
    static DICTIONARY: OnceLock<Dictionary> = OnceLock::new();
    DICTIONARY.get_or_init(|| {
        let mut out = Dictionary::default();
        for line in include_str!("../catalog/share-dictionary.txt").lines() {
            let mut parts = line.split('|');
            let mut next = || parts.next().unwrap_or_default();
            match next() {
                "" => {}
                "rev" => out.rev = next().parse().unwrap_or(1),
                "port" => out.ports.push(PortRow {
                    name: next(),
                    family: next(),
                    launcher: next(),
                    weight: next().parse().unwrap_or(1),
                }),
                "mod" => out.mods.push(ModRow {
                    id: next(),
                    source: next(),
                    weight: next().parse().unwrap_or(1),
                }),
                _ => out.rows.extend(row(out.rev, line)),
            }
        }
        out
    })
}

pub(crate) fn port_title(name: &str) -> String {
    dictionary()
        .ports
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(name))
        .map_or(name, |p| p.name)
        .to_owned()
}

fn letter(family: &str, launcher: &str) -> char {
    match (launcher, family) {
        ("Vodka", _) => 'V',
        ("Tequila", _) => 'T',
        ("Whiskey", _) => 'W',
        ("Mandy", _) | (_, "mandy") => 'M',
        (_, "larp") => 'L',
        _ => 'O',
    }
}

pub(crate) fn current(group: Group, key: &str) -> &str {
    if group == Group::Game {
        crate::larp_settings::current_key(key)
    } else {
        key
    }
}

fn row_for(group: Group, key: &str, port: char) -> Option<&'static Row> {
    let key = current(group, key);
    dictionary().rows.iter().find(|r| {
        r.group == group && r.key == key && (group != Group::Own || r.ports.contains(port))
    })
}

pub(crate) fn changed(shared: &Shared) -> Vec<(Group, String, String)> {
    let port = letter(&shared.made.family, &shared.made.launcher);
    let order = |group: Group, key: &str| {
        let key = current(group, key);
        dictionary()
            .rows
            .iter()
            .position(|r| r.group == group && r.key == key)
            .unwrap_or(usize::MAX)
    };
    let mut out: Vec<(Group, String, String)> = shared
        .values
        .iter()
        .flat_map(|(group, entries)| entries.iter().map(|(k, v)| (*group, k.clone(), v.clone())))
        .filter(|(group, key, value)| match row_for(*group, key, port) {
            Some(row) => row.stay != value,
            None => *group != Group::Game || value != crate::larp_settings::DEFAULT,
        })
        .collect();
    out.sort_by_key(|(group, key, _)| order(*group, key));
    out
}

const TOP: u64 = 1 << 32;
const HALF: u64 = TOP / 2;
const QUARTER: u64 = TOP / 4;

struct Writer {
    low: u64,
    high: u64,
    waiting: usize,
    bits: Vec<bool>,
}

impl Writer {
    fn new() -> Writer {
        Writer {
            low: 0,
            high: TOP - 1,
            waiting: 0,
            bits: Vec::new(),
        }
    }

    fn put(&mut self, bit: bool) {
        self.bits.push(bit);
        for _ in 0..std::mem::take(&mut self.waiting) {
            self.bits.push(!bit);
        }
    }

    fn narrow(&mut self, from: u64, size: u64, total: u64) {
        let range = self.high - self.low + 1;
        self.high = self.low + range * (from + size) / total - 1;
        self.low += range * from / total;
        loop {
            if self.high < HALF {
                self.put(false);
            } else if self.low >= HALF {
                self.put(true);
                self.low -= HALF;
                self.high -= HALF;
            } else if self.low >= QUARTER && self.high < HALF + QUARTER {
                self.waiting += 1;
                self.low -= QUARTER;
                self.high -= QUARTER;
            } else {
                break;
            }
            self.low *= 2;
            self.high = self.high * 2 + 1;
        }
    }

    fn finish(mut self) -> Vec<bool> {
        let least = u32::from(self.waiting > 0);
        for width in least..=32 {
            let step = 1u64 << (32 - width);
            let value = self.low.div_ceil(step) * step;
            if value <= self.high {
                for i in 0..width {
                    self.put((value >> (31 - i)) & 1 == 1);
                }
                break;
            }
        }
        self.bits
    }
}

struct Reader {
    low: u64,
    high: u64,
    value: u64,
    bits: Vec<bool>,
    at: usize,
}

impl Reader {
    fn new(bits: Vec<bool>) -> Reader {
        let mut out = Reader {
            low: 0,
            high: TOP - 1,
            value: 0,
            bits,
            at: 0,
        };
        for _ in 0..32 {
            out.value = out.value * 2 + out.bit();
        }
        out
    }

    fn bit(&mut self) -> u64 {
        let bit = self.bits.get(self.at).copied().unwrap_or(false);
        self.at += 1;
        u64::from(bit)
    }

    fn place(&self, total: u64) -> u64 {
        ((self.value - self.low + 1) * total - 1) / (self.high - self.low + 1)
    }

    fn narrow(&mut self, from: u64, size: u64, total: u64) -> Result<(), Refused> {
        let range = self.high - self.low + 1;
        self.high = self.low + range * (from + size) / total - 1;
        self.low += range * from / total;
        loop {
            let off = if self.high < HALF {
                0
            } else if self.low >= HALF {
                HALF
            } else if self.low >= QUARTER && self.high < HALF + QUARTER {
                QUARTER
            } else {
                break;
            };
            self.low = (self.low - off) * 2;
            self.high = (self.high - off) * 2 + 1;
            self.value = (self.value - off) * 2 + self.bit();
        }
        if self.at > self.bits.len() + 32 {
            return Err(Refused::Damaged);
        }
        Ok(())
    }
}

enum Coder {
    Write(Writer),
    Read(Reader),
}

impl Coder {
    fn pass(&mut self, value: usize, weights: &[u32]) -> Result<usize, Refused> {
        let sum = |list: &[u32]| list.iter().map(|w| u64::from(*w)).sum::<u64>();
        let total = sum(weights);
        match self {
            Coder::Write(w) => {
                let size = *weights.get(value).ok_or(Refused::Damaged)?;
                w.narrow(sum(&weights[..value]), u64::from(size), total);
                Ok(value)
            }
            Coder::Read(r) => {
                let place = r.place(total);
                let mut from = 0;
                for (i, w) in weights.iter().enumerate() {
                    let size = u64::from(*w);
                    if place < from + size {
                        r.narrow(from, size, total)?;
                        return Ok(i);
                    }
                    from += size;
                }
                Err(Refused::Damaged)
            }
        }
    }

    fn flag(&mut self, on: bool, weight: u32, of: u32) -> Result<bool, Refused> {
        Ok(self.pass(usize::from(on), &[of - weight, weight])? == 1)
    }

    fn even(&mut self, value: usize, of: usize) -> Result<usize, Refused> {
        let of = of as u64;
        match self {
            Coder::Write(w) => {
                w.narrow(value as u64, 1, of);
                Ok(value)
            }
            Coder::Read(r) => {
                let place = r.place(of);
                r.narrow(place, 1, of)?;
                Ok(place as usize)
            }
        }
    }

    fn number(&mut self, value: usize) -> Result<usize, Refused> {
        const WIDTHS: &[u32] = &[60, 10, 8, 6, 4, 3, 2, 1, 1, 1];
        let width = self.pass((value + 1).ilog2() as usize, WIDTHS)?;
        let base = 1usize << width;
        Ok(base + self.even((value + 1).max(base) - base, base)? - 1)
    }

    fn text(&mut self, given: &str, ink: &mut [u32]) -> Result<String, Refused> {
        let bytes = given.as_bytes();
        if bytes.len() > MAX_TEXT {
            return Err(Refused::TooBig);
        }
        let mut out: Vec<u8> = Vec::new();
        loop {
            let next = bytes.get(out.len()).map_or(END, |b| usize::from(*b));
            let got = self.pass(next, ink)?;
            if got == END {
                break;
            }
            if out.len() >= MAX_TEXT {
                return Err(Refused::Damaged);
            }
            ink[got] += INK;
            out.push(got as u8);
        }
        String::from_utf8(out).map_err(|_| Refused::Damaged)
    }

    fn word(
        &mut self,
        given: &str,
        list: &[&str],
        weights: &[u32],
        ink: &mut [u32],
    ) -> Result<String, Refused> {
        let at = list.iter().position(|v| *v == given).unwrap_or(list.len());
        match list.get(self.pass(at, weights)?) {
            Some(known) => Ok((*known).to_owned()),
            None => self.text(given, ink),
        }
    }
}

fn inks() -> Vec<u32> {
    let mut out: Vec<u32> = (0..=255u8)
        .map(|b| match b {
            b'e' | b't' | b'a' | b'o' | b'i' | b'n' | b's' | b'r' => 10,
            b'l' | b'h' | b'd' | b'c' | b'u' | b'm' | b'p' | b'f' | b'g' => 7,
            b'0'..=b'9' | b'.' | b'-' | b'/' | b'_' | b'y' | b'w' | b'b' | b'v' | b'k' => 5,
            b' ' | b'x' | b'j' | b'q' | b'z' | 0xd8..=0xd9 => 3,
            b'A'..=b'Z' => 2,
            _ => 1,
        })
        .collect();
    out.push(14);
    out
}

struct Walked {
    shared: Shared,
    newer: bool,
}

fn index_of(list: &[&str], value: &str) -> usize {
    list.iter().position(|v| *v == value).map_or(0, |i| i + 1)
}

fn named(list: &[&str], at: usize) -> String {
    at.checked_sub(1)
        .and_then(|i| list.get(i))
        .map(|v| (*v).to_owned())
        .unwrap_or_default()
}

fn walk(c: &mut Coder, given: &Shared, rev: u32) -> Result<Walked, Refused> {
    let book = dictionary();
    let mut ink = inks();
    let mut out = Shared::default();
    let rev = c.number(rev as usize - 1)? as u32 + 1;

    let made = &given.made;
    let port_weights: Vec<u32> = book
        .ports
        .iter()
        .map(|p| p.weight)
        .chain(std::iter::once(3))
        .collect();
    let known = book
        .ports
        .iter()
        .position(|p| p.name.eq_ignore_ascii_case(&made.port))
        .unwrap_or(book.ports.len());
    let port = book.ports.get(c.pass(known, &port_weights)?);
    out.made.port = match port {
        Some(p) => p.name.to_owned(),
        None => c.text(&made.port, &mut ink)?,
    };
    let usual = port.is_some_and(|p| p.family == made.family && p.launcher == made.launcher);
    if port.is_some() && c.flag(usual, 30, 31)? {
        if let Some(p) = port {
            out.made.family = p.family.to_owned();
            out.made.launcher = p.launcher.to_owned();
        }
    } else {
        out.made.family = named(
            FAMILIES,
            c.even(index_of(FAMILIES, &made.family), FAMILIES.len() + 1)?,
        );
        out.made.launcher = named(
            LAUNCHERS,
            c.even(index_of(LAUNCHERS, &made.launcher), LAUNCHERS.len() + 1)?,
        );
    }
    out.made.goal = named(GOALS, c.pass(index_of(GOALS, &made.goal), &[6, 3, 3, 3])?);
    out.made.vendor = named(
        VENDORS,
        c.pass(index_of(VENDORS, &made.vendor), &[1, 14, 5, 2, 1, 1])?,
    );
    out.made.vram = named(
        TIERS,
        c.pass(index_of(TIERS, &made.vram), &[1, 2, 3, 8, 6, 6])?,
    );
    let port = letter(&out.made.family, &out.made.launcher);

    let mut here: Vec<Group> = Vec::new();
    for group in Group::ALL {
        let weight = match group {
            Group::Own if !matches!(port, 'V' | 'T' | 'W' | 'M') => 1,
            Group::Game if port == 'O' => 1,
            Group::Dvr | Group::Own | Group::Game => 15,
            Group::Switches => 8,
            Group::Look => 4,
        };
        if c.flag(given.values.contains_key(&group), weight, 16)? {
            here.push(group);
            out.values.entry(group).or_default();
        }
    }
    for since in 1..=rev.min(book.rev) {
        for group in &here {
            rows(c, given, &mut out, *group, port, since, &mut ink)?;
        }
        if since == 1 {
            words(c, given, &mut out, port, &mut ink)?;
            mods(c, given, &mut out, &mut ink)?;
            cars(c, given, &mut out, &mut ink)?;
        }
    }
    Ok(Walked {
        shared: out,
        newer: rev > book.rev,
    })
}

fn rows(
    c: &mut Coder,
    given: &Shared,
    out: &mut Shared,
    group: Group,
    port: char,
    since: u32,
    ink: &mut [u32],
) -> Result<(), Refused> {
    let mut heat = 0;
    for row in dictionary()
        .rows
        .iter()
        .filter(|r| r.since == since && r.group == group)
    {
        let offered = row.ports.contains(port);
        if group == Group::Own && !offered {
            continue;
        }
        let custom = out
            .values
            .get(&group)
            .and_then(|v| v.get("look"))
            .is_some_and(|look| look == "custom");
        if group == Group::Look && tune_key(row.key) && !custom {
            continue;
        }
        let now = given.values.get(&group).and_then(|v| {
            v.get(row.key).or_else(|| {
                v.iter()
                    .find(|(key, _)| current(group, key) == row.key)
                    .map(|(_, value)| value)
            })
        });
        let rare = row.change <= RARE;
        let weight = match (offered, rare) {
            (false, _) => 1,
            (true, true) => row.change + heat,
            (true, false) => row.change,
        };
        let entries = out.values.entry(group).or_default();
        if c.flag(now.is_some_and(|v| v != row.stay), weight, SHARE)? {
            let value = c.word(
                now.map(String::as_str).unwrap_or_default(),
                &row.values,
                &row.weights,
                ink,
            )?;
            entries.insert(row.key.to_owned(), value);
            if rare {
                heat = (heat + HEAT).min(HEAT_MOST);
            }
        } else if offered {
            entries.insert(row.key.to_owned(), row.stay.to_owned());
            out.implied.insert((group, row.key.to_owned()));
        }
    }
    Ok(())
}

fn words(
    c: &mut Coder,
    given: &Shared,
    out: &mut Shared,
    port: char,
    ink: &mut [u32],
) -> Result<(), Refused> {
    let list: Vec<(Group, &String, &String)> = given
        .values
        .iter()
        .flat_map(|(group, entries)| entries.iter().map(|(k, v)| (*group, k, v)))
        .filter(|(group, key, value)| {
            row_for(*group, key, port).is_none()
                && (*group != Group::Game || *value != crate::larp_settings::DEFAULT)
        })
        .take(MAX_LINES)
        .collect();
    let count = c.number(list.len())?;
    if count > MAX_LINES {
        return Err(Refused::Damaged);
    }
    for i in 0..count {
        let (group, key, value) = list.get(i).map_or((Group::Dvr, "", ""), |(g, k, v)| {
            (*g, k.as_str(), v.as_str())
        });
        let at = Group::ALL.iter().position(|g| *g == group).unwrap_or(0);
        let group = Group::ALL[c.even(at, Group::ALL.len())?];
        let key = c.text(key, ink)?;
        let value = c.text(value, ink)?;
        out.values.entry(group).or_default().insert(key, value);
    }
    Ok(())
}

fn mods(c: &mut Coder, given: &Shared, out: &mut Shared, ink: &mut [u32]) -> Result<(), Refused> {
    let book = dictionary();
    let weights: Vec<u32> = book.mods.iter().map(|m| m.weight).collect();
    let count = c.number(given.mods.len().min(MAX_MODS))?;
    if count > MAX_MODS {
        return Err(Refused::Damaged);
    }
    let blank = ModNote::default();
    for i in 0..count {
        let m = given.mods.get(i).unwrap_or(&blank);
        let known = book
            .mods
            .iter()
            .position(|k| k.id == m.id && (m.source.is_empty() || k.source == m.source));
        let from_source =
            !m.source.is_empty() && crate::dvr_mod_engine::library_id(&m.source) == m.id;
        let kind = match (known, from_source) {
            (Some(_), _) => 0,
            (None, true) => 1,
            (None, false) => 2,
        };
        let (id, source) = match c.pass(kind, &[8, 3, 1])? {
            0 => {
                let row = &book.mods[c.pass(known.unwrap_or(0), &weights)?];
                (row.id.to_owned(), row.source.to_owned())
            }
            1 => {
                let source = c.text(&m.source, ink)?;
                (crate::dvr_mod_engine::library_id(&source), source)
            }
            _ => (c.text(&m.id, ink)?, c.text(&m.source, ink)?),
        };
        let version = c.text(&m.version, ink)?;
        let off = c.flag(m.off, 1, 8)?;
        out.mods.push(ModNote {
            id,
            version,
            source,
            off,
        });
    }
    Ok(())
}

fn cars(c: &mut Coder, given: &Shared, out: &mut Shared, ink: &mut [u32]) -> Result<(), Refused> {
    const SCHEMES: &[&str] = &["https://www.", "https://", "http://", ""];
    let count = c.number(given.cars.len().min(MAX_CARS))?;
    if count > MAX_CARS {
        return Err(Refused::Damaged);
    }
    let blank = CarNote::default();
    for i in 0..count {
        let one = given.cars.get(i).unwrap_or(&blank);
        let car = c.text(&one.car, ink)?;
        let name = c.text(&one.name, ink)?;
        let latin = c.text(&one.latin, ink)?;
        let at = SCHEMES
            .iter()
            .position(|s| one.link.starts_with(s))
            .unwrap_or(SCHEMES.len() - 1);
        let scheme = SCHEMES[c.pass(at, &[6, 6, 1, 6])?];
        let rest = c.text(one.link.strip_prefix(scheme).unwrap_or(&one.link), ink)?;
        out.cars.push(CarNote {
            car,
            name,
            latin,
            link: format!("{scheme}{rest}"),
        });
    }
    Ok(())
}

fn rest_of(symbols: &[u8]) -> u32 {
    let mut rest = 0xf_ffff;
    for symbol in symbols {
        for i in (0..5).rev() {
            rest = (rest << 1) ^ (u32::from((symbol >> i) & 1) << 20);
            if rest & 0x10_0000 != 0 {
                rest ^= POLY;
            }
        }
    }
    rest & 0xf_ffff
}

fn needed(shared: &Shared) -> u32 {
    let port = letter(&shared.made.family, &shared.made.launcher);
    changed(shared)
        .iter()
        .filter_map(|(group, key, _)| row_for(*group, key, port))
        .map(|row| row.since)
        .max()
        .unwrap_or(1)
}

pub(crate) fn encode(shared: &Shared) -> Result<String, Refused> {
    let mut coder = Coder::Write(Writer::new());
    walk(&mut coder, shared, needed(shared))?;
    let Coder::Write(writer) = coder else {
        return Err(Refused::Damaged);
    };
    let mut symbols: Vec<u8> = writer
        .finish()
        .chunks(5)
        .map(|five| {
            five.iter()
                .enumerate()
                .fold(0, |n, (i, bit)| n | (u8::from(*bit) << (4 - i)))
        })
        .collect();
    while symbols.len() + CHECK < LEAST {
        symbols.push(0);
    }
    let rest = rest_of(&symbols);
    symbols.extend((0..CHECK).rev().map(|i| ((rest >> (5 * i)) & 31) as u8));
    let mut out = String::from(PREFIX);
    out.extend(symbols.iter().map(|s| char::from(SYMBOLS[usize::from(*s)])));
    if out.len() > MAX_CODE {
        return Err(Refused::TooBig);
    }
    Ok(out)
}

fn symbol(c: char) -> Option<u8> {
    let c = match c.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        c => c,
    };
    SYMBOLS
        .iter()
        .position(|s| char::from(*s) == c)
        .map(|i| i as u8)
}

fn unseen(c: char) -> bool {
    matches!(c, '-' | '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

fn sound(symbols: &[u8]) -> bool {
    symbols.len() >= LEAST && {
        let (body, tail) = symbols.split_at(symbols.len() - CHECK);
        tail.iter().fold(0, |n, s| (n << 5) | u32::from(*s)) == rest_of(body)
    }
}

fn gather(text: &str) -> (Vec<u8>, bool) {
    let mut symbols = Vec::new();
    let mut chunks = 0;
    let mut space = false;
    for c in text.chars() {
        if unseen(c) {
            continue;
        }
        if c.is_whitespace() {
            space = true;
            continue;
        }
        let Some(s) = symbol(c) else { break };
        if space && !symbols.is_empty() {
            chunks += 1;
            if sound(&symbols) {
                return (symbols, true);
            }
            if chunks > MAX_CHUNKS {
                break;
            }
        }
        space = false;
        symbols.push(s);
    }
    let fine = sound(&symbols);
    (symbols, fine)
}

fn open(symbols: &[u8]) -> Result<Decoded, Refused> {
    let body = &symbols[..symbols.len() - CHECK];
    let bits = body
        .iter()
        .flat_map(|s| (0..5).rev().map(move |i| (s >> i) & 1 == 1))
        .collect();
    let mut coder = Coder::Read(Reader::new(bits));
    let walked = walk(&mut coder, &Shared::default(), 1)?;
    Ok(tidy(walked))
}

pub(crate) fn read(text: &str) -> Option<Result<Decoded, Refused>> {
    let upper = text.to_ascii_uppercase();
    let mut seen = false;
    for (at, _) in upper.match_indices(NAME) {
        let rest = upper[at + NAME.len()..]
            .trim_start_matches(|c: char| c == '.' || c == ':' || c.is_whitespace() || unseen(c));
        let (symbols, fine) = gather(rest);
        if fine {
            return Some(open(&symbols));
        }
        seen |= symbols.len() >= LEAST || rest.is_empty() || upper[at..].starts_with(PREFIX);
    }
    if seen {
        return Some(Err(Refused::Damaged));
    }
    let bare = text.trim();
    let alone = bare.len() <= MAX_CODE && bare.chars().all(|c| unseen(c) || symbol(c).is_some());
    let (symbols, fine) = if alone { gather(bare) } else { return None };
    (fine && symbols.len() >= CHECK * 3).then(|| open(&symbols))
}

fn tidy(walked: Walked) -> Decoded {
    let Walked { shared: raw, newer } = walked;
    let mut skipped = Vec::new();
    let mut out = Shared {
        made: raw.made,
        implied: raw.implied,
        ..Shared::default()
    };
    out.made.port = port_name(&out.made.port);
    for (group, entries) in raw.values {
        for (key, value) in entries {
            let why = if !clean_key(&key) {
                Some(Why::Unknown)
            } else if blocked(&key) {
                Some(Why::Blocked)
            } else if clean_text(&value).is_none()
                || (group == Group::Switches && !matches!(value.as_str(), "on" | "off"))
            {
                Some(Why::Value)
            } else {
                None
            };
            match why {
                Some(why) => skipped.push(Skip {
                    key: format!("{}.{}", group.name(), shown(&key)),
                    why,
                }),
                None => {
                    out.values.entry(group).or_default().insert(key, value);
                }
            }
        }
    }
    for m in raw.mods {
        if !mod_id(&m.id) || blocked(&m.id) {
            skipped.push(Skip {
                key: format!("mods.{}", shown(&m.id)),
                why: if blocked(&m.id) {
                    Why::Blocked
                } else {
                    Why::Value
                },
            });
        } else if !out.mods.iter().any(|o| o.id == m.id) {
            out.mods.push(ModNote {
                version: mod_version(&m.version),
                source: mod_source(&m.source),
                off: m.off,
                id: m.id,
            });
        }
    }
    let cars = raw.cars.len();
    out.cars = crate::car_notes::tidy(raw.cars);
    if out.cars.len() < cars {
        skipped.push(Skip {
            key: "cars".into(),
            why: Why::Value,
        });
    }
    skipped.truncate(MAX_SKIPPED);
    if newer {
        skipped.push(Skip {
            key: String::new(),
            why: Why::Newer,
        });
    }
    Decoded {
        shared: out,
        skipped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::share_settings::decode;
    use std::collections::BTreeMap;

    const PORTS: &[(&str, &str, &str)] = &[
        ("Vodka", "larp", "Vodka"),
        ("Tequila", "larp", "Tequila"),
        ("Whiskey", "larp", "Whiskey"),
        ("Mandy", "mandy", "Mandy"),
        ("LarpCity", "larp", ""),
        ("VIctory", "victory", ""),
        ("Darner", "darner", ""),
        ("My own build (2)", "larp", "Vodka"),
        ("", "", ""),
    ];

    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, of: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % of as u64) as usize
        }
    }

    fn plain(port: &(&str, &str, &str)) -> Shared {
        let mut out = Shared::default();
        out.made.port = port.0.into();
        out.made.family = port.1.into();
        out.made.launcher = port.2.into();
        out.made.vendor = "nvidia".into();
        out.made.vram = "8".into();
        let kind = letter(port.1, port.2);
        for row in dictionary()
            .rows
            .iter()
            .filter(|r| r.ports.contains(kind) && r.group != Group::Look)
        {
            put(&mut out, row.group, row.key, row.stay);
        }
        out
    }

    fn put(shared: &mut Shared, group: Group, key: &str, value: &str) {
        shared
            .values
            .entry(group)
            .or_default()
            .insert(key.to_owned(), value.to_owned());
    }

    fn comes_back(shared: &Shared) -> String {
        let code = encode(shared).unwrap();
        let back = decode(&code).unwrap();
        assert!(back.skipped.is_empty(), "{code} {:?}", back.skipped);
        assert_eq!(back.shared.made, shared.made, "{code}");
        assert_eq!(back.shared.values, shared.values, "{code}");
        assert_eq!(back.shared.mods, shared.mods, "{code}");
        assert_eq!(back.shared.cars, shared.cars, "{code}");
        code
    }

    #[test]
    fn every_numbered_value_comes_back_on_every_port() {
        for port in PORTS {
            let kind = letter(port.1, port.2);
            let base = plain(port);
            comes_back(&base);
            for row in dictionary()
                .rows
                .iter()
                .filter(|r| r.ports.contains(kind) && r.group != Group::Look)
            {
                let other = (row.group != Group::Switches).then_some("7.25");
                for value in row.values.iter().copied().chain(other) {
                    let mut one = base.clone();
                    put(&mut one, row.group, row.key, value);
                    comes_back(&one);
                }
            }
        }
    }

    #[test]
    fn whole_setups_come_back_whatever_is_in_them() {
        let mut dice = Dice(7);
        for round in 0..400 {
            let port = &PORTS[round % PORTS.len()];
            let kind = letter(port.1, port.2);
            let mut one = plain(port);
            one.made.goal = GOALS[dice.roll(GOALS.len())].into();
            one.made.vendor = VENDORS[dice.roll(VENDORS.len())].into();
            one.made.vram = TIERS[dice.roll(TIERS.len())].into();
            let often = 1 + dice.roll(30);
            for row in dictionary()
                .rows
                .iter()
                .filter(|r| r.ports.contains(kind) && r.group != Group::Look)
            {
                if dice.roll(often) == 0 {
                    let value = row.values[dice.roll(row.values.len())];
                    put(&mut one, row.group, row.key, value);
                }
            }
            if dice.roll(3) == 0 {
                put(&mut one, Group::Look, "look", "custom");
                put(&mut one, Group::Look, "performance", "off");
                for a in crate::reshade::ADJUSTS {
                    put(&mut one, Group::Look, a.id, "0.15");
                }
            } else if dice.roll(3) == 0 {
                put(&mut one, Group::Look, "look", "vivid");
                put(&mut one, Group::Look, "performance", "on");
            }
            if dice.roll(4) == 0 {
                put(
                    &mut one,
                    Group::Game,
                    "a_setting_nobody_numbered",
                    "2 levels up",
                );
                put(&mut one, Group::Dvr, "another_new_one", "on");
            }
            for i in 0..dice.roll(4) {
                let known = &dictionary().mods[dice.roll(dictionary().mods.len())];
                if one.mods.iter().any(|m| m.id == known.id) {
                    continue;
                }
                one.mods.push(ModNote {
                    id: known.id.into(),
                    version: format!("v1.{i}.0-beta-2"),
                    source: known.source.into(),
                    off: i == 1,
                });
            }
            if dice.roll(4) == 0 {
                one.mods.push(ModNote {
                    id: "lib-github-com-some-one-new-thing".into(),
                    version: "2026.12.29".into(),
                    source: "github.com/some.one/new_thing".into(),
                    off: false,
                });
                one.mods.push(ModNote {
                    id: "ownMod".into(),
                    version: String::new(),
                    source: String::new(),
                    off: true,
                });
                one.cars.push(CarNote {
                    car: "adder".into(),
                    name: "\u{644}\u{645}\u{628}\u{631}\u{642}\u{64a}\u{646}\u{64a} \u{1f697}"
                        .into(),
                    latin: "Lambo".into(),
                    link: "https://www.gta5-mods.com/vehicles/sian?x=1#y".into(),
                });
            }
            comes_back(&one);
        }
    }

    fn a_real_vodka() -> Shared {
        let mut one = plain(&PORTS[0]);
        one.made.goal = "balanced".into();
        for (key, value) in [
            ("upscaler", "dlss"),
            ("upscaler_mode", "balanced"),
            ("texture_detail", "2 levels down"),
            ("frame_generation", "2x"),
            ("upscaler_sharpening", "1"),
            ("frame_rate", "120"),
            ("first_person", "off"),
            ("motion_blur", "on"),
            ("frame_generator", "dlss"),
            ("ray_reconstruction", "off"),
            ("exposure", "+0.75"),
            ("hdr", "off"),
            ("neural_rendering_scale", "100%"),
            ("frame_warp", "off"),
            ("scaling_mode", "29/30"),
            ("dark_edges", "on"),
            ("reflex", "boost"),
            ("gamma", "30"),
            ("draw_scale", "60%"),
            ("crowd_density", "40%"),
            ("traffic_density", "40%"),
            ("heat_haze", "on"),
            ("vignette", "on"),
            ("depth_of_field", "on"),
            ("upscaler_sharpener", "rcas"),
            ("desired_fps", "60"),
        ] {
            put(&mut one, Group::Game, key, value);
        }
        put(&mut one, Group::Own, "resolution", "1920x1080");
        put(&mut one, Group::Own, "allow_tearing", "off");
        put(&mut one, Group::Own, "kept_mips_mb", "512");
        put(&mut one, Group::Own, "weather_fix", "on");
        put(&mut one, Group::Own, "gpu_crash_diagnostics", "on");
        one
    }

    const FIRST: &str = "DVR2.32PM80PJTSHY9TGQC1HA3GWZAQWW1FG8BR9";
    const IN_WORDS: &str = "DVR2.32PM80PJTSHY9TGQC1HA3GWZAQWW1G04YJXXAZY3TQ5G4C226B";

    #[test]
    fn a_code_fits_in_one_line_of_a_chat() {
        let code = comes_back(&a_real_vodka());
        assert!(code.len() <= 60, "{} {code}", code.len());
        let plain = comes_back(&plain(&PORTS[3]));
        assert!(plain.len() <= 16, "{} {plain}", plain.len());
        assert_eq!(changed(&a_real_vodka()).len(), 31);
        assert_eq!(changed(&a_real_vodka())[0].1, "upscaler");
    }

    #[test]
    fn codes_already_sent_keep_their_meaning() {
        let numbered = include_str!("../catalog/share-dictionary.txt");
        let first: String = numbered
            .lines()
            .take_while(|line| *line != "rev|2")
            .flat_map(|line| [line, "\n"])
            .collect();
        assert_eq!(
            ring::digest::digest(&ring::digest::SHA256, first.as_bytes())
                .as_ref()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
            "e16c0d881251ada21238bcaca2b490552e45b1cd61b57170706b2a5ddf19fd5f",
            "numbered lines never change: add new ones after a new rev line"
        );
        assert_eq!(encode(&a_real_vodka()).unwrap(), FIRST);
        assert_eq!(decode(FIRST).unwrap().shared.values, a_real_vodka().values);
        let mut worded = a_real_vodka();
        put(&mut worded, Group::Game, "rain_fix", "on");
        assert_eq!(encode(&worded).unwrap(), IN_WORDS);
        assert_eq!(decode(IN_WORDS).unwrap().shared.values, worded.values);
    }

    #[test]
    fn old_long_codes_are_still_read_and_come_back_short() {
        for (old, most, launcher) in [
            (
                include_str!("../fixtures/share/vodka-old-code.txt"),
                44,
                "Vodka",
            ),
            (
                include_str!("../fixtures/share/mandy-old-code.txt"),
                26,
                "Mandy",
            ),
        ] {
            assert!(old.len() > 1800);
            let mut read = decode(old).unwrap();
            assert_eq!(read.skipped, []);
            read.shared.made.launcher = launcher.into();
            let game = read.shared.values.get_mut(&Group::Game).unwrap();
            assert!(game.len() > 110);
            game.remove("language");
            let short = encode(&read.shared).unwrap();
            assert!(short.len() <= most, "{} {short}", short.len());
            let back = decode(&short).unwrap();
            assert_eq!(back.skipped, []);
            for (group, entries) in &read.shared.values {
                for (key, value) in entries {
                    let name = current(*group, key);
                    assert_eq!(back.shared.values[group].get(name), Some(value), "{key}");
                }
            }
            read.shared.mods = [
                (
                    "enmaArabic",
                    "v1.0.8-beta-2",
                    "git.gtahub.st/enma/gta6-arabic",
                ),
                ("hdrLarp", "v1.4.0", "github.com/sov87/hdr-larp"),
                (
                    "lib-github-com-avixwinner-open-all-interiors",
                    "v1",
                    "github.com/avixwinner/open-all-interiors",
                ),
                ("vicehook", "v0.14.0", "github.com/0x000null/vicehook"),
                ("viper", "v0.3.12", "github.com/viper-community/viper"),
                ("vise", "v0.8.0", "github.com/letilav0/vise"),
                (
                    "worldsmith",
                    "v2026.12.17",
                    "git.gtahub.st/worldsmith/worldsmithtrainervi",
                ),
                ("viceEmotes", "", "github.com/skicarver522/vi-emotes"),
            ]
            .map(|(id, version, source)| ModNote {
                id: id.into(),
                version: version.into(),
                source: source.into(),
                off: false,
            })
            .into();
            let modded = encode(&read.shared).unwrap();
            assert!(modded.len() <= 172, "{} {modded}", modded.len());
            assert_eq!(decode(&modded).unwrap().shared.mods, read.shared.mods);
        }
    }

    #[test]
    fn a_wrong_missing_extra_or_swapped_character_is_always_caught() {
        let code = encode(&a_real_vodka()).unwrap();
        let body: Vec<char> = code[PREFIX.len()..].chars().collect();
        let refused = |body: &[char], what: &str| {
            let text: String = PREFIX.chars().chain(body.iter().copied()).collect();
            assert_eq!(decode(&text), Err(Refused::Damaged), "{what} {text}");
        };
        for at in 0..body.len() {
            for s in SYMBOLS {
                let mut wrong = body.clone();
                wrong[at] = char::from(*s);
                if wrong != body {
                    refused(&wrong, "wrong");
                }
            }
            let mut short = body.clone();
            short.remove(at);
            refused(&short, "missing");
            let mut long = body.clone();
            long.insert(at, 'X');
            refused(&long, "extra");
            if at + 1 < body.len() && body[at] != body[at + 1] {
                let mut swapped = body.clone();
                swapped.swap(at, at + 1);
                refused(&swapped, "swapped");
            }
        }
        for a in 0..body.len() {
            for b in a + 1..body.len() {
                let mut two = body.clone();
                two[a] = if two[a] == '7' { '8' } else { '7' };
                two[b] = if two[b] == 'Q' { 'R' } else { 'Q' };
                refused(&two, "two wrong");
            }
        }
        refused(&body[..body.len() / 2], "half");
        assert_eq!(decode("DVR2."), Err(Refused::Damaged));
    }

    #[test]
    fn a_code_is_read_the_way_people_paste_it() {
        let want = decode(&encode(&a_real_vodka()).unwrap()).unwrap();
        let code = encode(&a_real_vodka()).unwrap();
        let body = &code[PREFIX.len()..];
        let (one, two) = body.split_at(17);
        for text in [
            format!("Vodka \u{b7} Balanced \u{b7} {code}"),
            format!("\u{62c}\u{631}\u{628} {code} \u{648}\u{642}\u{644} \u{644}\u{64a}"),
            format!("\u{2068}{code}\u{2069} enjoy"),
            format!("`{code}`"),
            format!("**{code}**."),
            code.to_ascii_lowercase(),
            code.replace('0', "O").replace('1', "l"),
            format!("DVR2.{one}\r\n{two} thanks"),
            format!("DVR2.{one}-{two}"),
            format!("DVR2 {one}\u{200b}{two}"),
            format!("dvr2: {body}"),
            body.to_owned(),
            format!("  {body}\n"),
        ] {
            assert_eq!(decode(&text).as_ref(), Ok(&want), "{text}");
        }
        assert_eq!(decode("thanks a lot"), Err(Refused::NotCode));
        assert_eq!(decode("ABCDEFGHJKMNPQRS"), Err(Refused::NotCode));
        assert_eq!(decode("DVR3.ABCDEFGH"), Err(Refused::Version));
    }

    fn sealed(symbols: &[u8]) -> String {
        let rest = rest_of(symbols);
        PREFIX
            .chars()
            .chain(
                symbols
                    .iter()
                    .copied()
                    .chain((0..CHECK).rev().map(|i| ((rest >> (5 * i)) & 31) as u8))
                    .map(|s| char::from(SYMBOLS[usize::from(s)])),
            )
            .collect()
    }

    fn harmless(d: &Decoded) {
        for entries in d.shared.values.values() {
            for (key, value) in entries {
                assert!(clean_key(key) && !blocked(key), "{key}");
                assert!(clean_text(value).is_some(), "{key} {value}");
                assert!(!value.contains(['\\', ':', '=', '\n', ';', '"', '$', '&']));
            }
        }
        for m in &d.shared.mods {
            assert!(mod_id(&m.id) && !blocked(&m.id), "{}", m.id);
            assert_eq!(mod_source(&m.source), m.source);
            assert_eq!(mod_version(&m.version), m.version);
        }
        assert_eq!(crate::car_notes::tidy(d.shared.cars.clone()), d.shared.cars);
        assert_eq!(port_name(&d.shared.made.port), d.shared.made.port);
        assert!(d.shared.mods.len() <= MAX_MODS && d.shared.cars.len() <= MAX_CARS);
        assert!(d.skipped.len() <= MAX_SKIPPED + 1);
    }

    #[test]
    fn nonsense_with_a_right_check_never_breaks_anything() {
        let mut dice = Dice(99);
        let mut read = 0;
        for round in 0..6000 {
            let length = 2 + dice.roll(if round % 50 == 0 { 3000 } else { 90 });
            let symbols: Vec<u8> = (0..length).map(|_| dice.roll(32) as u8).collect();
            match decode(&sealed(&symbols)) {
                Ok(d) => {
                    read += 1;
                    harmless(&d);
                }
                Err(why) => assert!(matches!(why, Refused::Damaged), "{why:?}"),
            }
        }
        assert!(read > 0);
        for value in [0u8, 31, 16] {
            for length in [2usize, 40, 4000, 60_000] {
                if let Ok(d) = decode(&sealed(&vec![value; length])) {
                    harmless(&d);
                }
            }
        }
        for _ in 0..4000 {
            let text: String = (0..dice.roll(300))
                .map(|_| char::from_u32(dice.roll(0x2100) as u32).unwrap_or('D'))
                .collect();
            let _ = decode(&text);
            let _ = decode(&format!("DVR2.{text}"));
            let _ = decode(&format!("{text}DVR2"));
        }
        assert_eq!(decode(&sealed(&vec![1; MAX_CODE])), Err(Refused::TooBig));
    }

    #[test]
    fn a_strangers_code_brings_no_paths_commands_or_switches() {
        let mut bad = plain(&PORTS[0]);
        put(&mut bad, Group::Own, "unlock_dlc", "on");
        put(&mut bad, Group::Own, "extra_switches", "LARP_OWNED=1");
        put(&mut bad, Group::Game, "larp_owned", "1");
        put(&mut bad, Group::Game, "game_path", "on");
        put(&mut bad, Group::Game, "LARP_DLL", "on");
        put(&mut bad, Group::Game, "upscaler", "C:\\x\\a.exe");
        put(&mut bad, Group::Game, "gamma", "30\n[boot]\nrun = a.exe");
        put(&mut bad, Group::Game, "taa", "$(calc)");
        put(&mut bad, Group::Switches, "roads", "maybe");
        for (id, source) in [
            ("../../evil", "github.com/a/b"),
            ("evil exe", ""),
            ("fine", "https://evil.example/x.exe"),
        ] {
            bad.mods.push(ModNote {
                id: id.into(),
                version: "1 & calc".into(),
                source: source.into(),
                off: false,
            });
        }
        bad.cars.push(CarNote {
            car: "adder".into(),
            name: "x".into(),
            latin: String::new(),
            link: "javascript:alert(1)".into(),
        });
        bad.made.port = "Vodka\u{202e} <b>".into();
        let read = decode(&encode(&bad).unwrap()).unwrap();
        harmless(&read);
        assert_eq!(read.shared.made.port, "Vodka b");
        assert!(read.shared.cars.is_empty());
        assert_eq!(
            read.shared.mods,
            [ModNote {
                id: "fine".into(),
                ..ModNote::default()
            }]
        );
        let why: BTreeMap<&str, Why> = read
            .skipped
            .iter()
            .map(|s| (s.key.as_str(), s.why))
            .collect();
        for key in [
            "own.unlock_dlc",
            "own.extra_switches",
            "game.larp_owned",
            "game.game_path",
        ] {
            assert_eq!(why.get(key), Some(&Why::Blocked), "{key}");
        }
        for key in [
            "game.upscaler",
            "game.gamma",
            "game.taa",
            "switches.roads",
            "cars",
        ] {
            assert_eq!(why.get(key), Some(&Why::Value), "{key}");
        }
        assert_eq!(why.get("game.LARP_DLL"), Some(&Why::Unknown));
    }

    #[test]
    fn a_code_from_a_newer_dictionary_is_read_as_far_as_possible() {
        let shared = a_real_vodka();
        let mut coder = Coder::Write(Writer::new());
        walk(&mut coder, &shared, 2).unwrap();
        for later in [5, 300, 77, 0, 511] {
            coder.even(later, 512).unwrap();
        }
        let Coder::Write(writer) = coder else {
            unreachable!()
        };
        let symbols: Vec<u8> = writer
            .finish()
            .chunks(5)
            .map(|five| {
                five.iter()
                    .enumerate()
                    .fold(0, |n, (i, bit)| n | (u8::from(*bit) << (4 - i)))
            })
            .collect();
        let read = decode(&sealed(&symbols)).unwrap();
        assert_eq!(read.shared.values, shared.values);
        assert_eq!(
            read.skipped,
            [Skip {
                key: String::new(),
                why: Why::Newer
            }]
        );
    }

    #[test]
    fn old_names_of_a_setting_meet_the_new_ones() {
        let mut old = plain(&PORTS[0]);
        let game = old.values.get_mut(&Group::Game).unwrap();
        game.remove("texture_distance_all");
        game.insert("tex_lod_scale_global".into(), "1.5".into());
        let read = decode(&encode(&old).unwrap()).unwrap().shared;
        assert_eq!(read.values[&Group::Game]["texture_distance_all"], "1.5");
        let here = [crate::share_settings::Setting::new(
            Group::Game,
            "tex_lod_scale_global",
            crate::share_settings::Choices::list(&["default", "1", "1.5"]),
            "default",
        )];
        let plan = crate::share_settings::plan(&read, &here);
        assert_eq!(plan.lines.len(), 1);
        assert_eq!(plan.lines[0].id, "game.tex_lod_scale_global");
        assert_eq!(plan.lines[0].to, "1.5");
    }
}
