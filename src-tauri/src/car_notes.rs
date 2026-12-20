use crate::share_settings::{base64url, from_base64url};
use serde::Serialize;
use serde_json::Value;

pub(crate) const PREFIX: &str = "DVRC1.";
pub(crate) const MAX_CARS: usize = 20;
pub(crate) const MAX_NAME: usize = 40;
pub(crate) const MAX_LINK: usize = 240;
const MAX_CAR: usize = 64;
const FORMAT: u8 = 1;
const MAX_BYTES: usize = 2048;
const CHECK_CHARS: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct CarNote {
    pub car: String,
    pub name: String,
    pub latin: String,
    pub link: String,
}

pub(crate) fn car_id(text: &str) -> Option<String> {
    let car = text.trim().to_ascii_lowercase();
    let fine = !car.is_empty()
        && car.len() <= MAX_CAR
        && car
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    fine.then_some(car)
}

pub(crate) fn clean_name(text: &str) -> Option<String> {
    let kept: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let name = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    (name.chars().count() <= MAX_NAME).then_some(name)
}

pub(crate) fn clean_latin(text: &str) -> Option<String> {
    let latin = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let fine = latin.len() <= MAX_NAME
        && latin
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-' | b'_' | b'.'));
    fine.then_some(latin)
}

pub(crate) fn clean_link(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return Some(String::new());
    }
    if text.len() > MAX_LINK || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let url = url::Url::parse(text).ok()?;
    let fine = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some_and(|h| !h.is_empty())
        && url.username().is_empty()
        && url.password().is_none();
    let out = url.to_string();
    (fine && out.len() <= MAX_LINK).then_some(out)
}

pub(crate) fn web_link(text: &str) -> Option<String> {
    clean_link(text).filter(|link| !link.is_empty())
}

pub(crate) fn note(car: &str, name: &str, latin: &str, link: &str) -> Option<CarNote> {
    Some(CarNote {
        car: car_id(car)?,
        name: clean_name(name)?,
        latin: clean_latin(latin)?,
        link: clean_link(link)?,
    })
}

pub(crate) fn tidy(list: Vec<CarNote>) -> Vec<CarNote> {
    let mut out: Vec<CarNote> = Vec::new();
    for c in list {
        if let Some(c) = note(&c.car, &c.name, &c.latin, &c.link) {
            if !out.iter().any(|o| o.car == c.car) && out.len() < MAX_CARS {
                out.push(c);
            }
        }
    }
    out
}

pub(crate) fn to_json(list: &[CarNote]) -> Value {
    Value::Array(
        list.iter()
            .map(|c| {
                Value::Array(vec![
                    Value::from(c.car.as_str()),
                    Value::from(c.name.as_str()),
                    Value::from(c.latin.as_str()),
                    Value::from(c.link.as_str()),
                ])
            })
            .collect(),
    )
}

pub(crate) fn from_json(value: &Value) -> Option<Vec<CarNote>> {
    let list = value.as_array()?;
    let field = |item: &[Value], at: usize| {
        item.get(at)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let read = list
        .iter()
        .take(MAX_CARS * 2)
        .filter_map(|item| {
            let item = item.as_array()?;
            Some(CarNote {
                car: field(item, 0),
                name: field(item, 1),
                latin: field(item, 2),
                link: field(item, 3),
            })
        })
        .collect();
    Some(tidy(read))
}

fn put(out: &mut Vec<u8>, text: &str) {
    out.push(text.len() as u8);
    out.extend_from_slice(text.as_bytes());
}

fn wrapped_len(bytes: usize) -> usize {
    PREFIX.len() + (bytes * 4).div_ceil(3) + 1 + CHECK_CHARS
}

fn check(bytes: &[u8]) -> String {
    base64url(&blake3::hash(bytes).as_bytes()[..6])
}

pub(crate) fn encode(list: &[CarNote], room: usize) -> Option<String> {
    let mut bytes = vec![FORMAT, 0];
    let mut count = 0u8;
    for c in tidy(list.to_vec()) {
        let mut one = Vec::new();
        for field in [&c.car, &c.name, &c.latin, &c.link] {
            if field.len() > 255 {
                one.clear();
                break;
            }
            put(&mut one, field);
        }
        if one.is_empty() {
            continue;
        }
        let size = bytes.len() + one.len();
        if size > MAX_BYTES || wrapped_len(size) > room {
            break;
        }
        bytes.extend(one);
        count += 1;
    }
    if count == 0 {
        return None;
    }
    bytes[1] = count;
    Some(format!("{PREFIX}{}.{}", base64url(&bytes), check(&bytes)))
}

fn token(text: &str) -> Option<&str> {
    let at = text.find(PREFIX)?;
    let body = &text[at + PREFIX.len()..];
    let len = body
        .bytes()
        .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        .count();
    Some(&body[..len])
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    fn text(&mut self) -> Option<String> {
        let len = usize::from(self.byte()?);
        if self.0.len() < len {
            return None;
        }
        let (head, rest) = self.0.split_at(len);
        self.0 = rest;
        String::from_utf8(head.to_vec()).ok()
    }
}

pub(crate) fn find(text: &str) -> Vec<CarNote> {
    let read = || -> Option<Vec<CarNote>> {
        let (payload, sum) = token(text)?.rsplit_once('.')?;
        if payload.is_empty() || payload.contains('.') || payload.len() > MAX_BYTES * 4 / 3 + 4 {
            return None;
        }
        let bytes = from_base64url(payload)?;
        if bytes.len() > MAX_BYTES || check(&bytes) != sum {
            return None;
        }
        let mut r = Reader(&bytes);
        if r.byte()? != FORMAT {
            return None;
        }
        let count = usize::from(r.byte()?);
        let mut list = Vec::new();
        for _ in 0..count {
            list.push(CarNote {
                car: r.text()?,
                name: r.text()?,
                latin: r.text()?,
                link: r.text()?,
            });
        }
        r.0.is_empty().then(|| tidy(list))
    };
    read().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(car: &str, name: &str, latin: &str, link: &str) -> CarNote {
        CarNote {
            car: car.into(),
            name: name.into(),
            latin: latin.into(),
            link: link.into(),
        }
    }

    #[test]
    fn names_latin_names_and_links_are_checked() {
        assert_eq!(car_id(" Adder "), Some("adder".into()));
        assert_eq!(car_id("../x"), None);
        assert_eq!(car_id(""), None);
        assert_eq!(
            clean_name("  لمبرقيني\t هوراكان \n").as_deref(),
            Some("لمبرقيني هوراكان")
        );
        assert_eq!(clean_name(&"ب".repeat(41)), None);
        assert_eq!(
            clean_name(&"ب".repeat(40)).map(|n| n.chars().count()),
            Some(40)
        );
        assert_eq!(clean_latin(" Lambo  STO ").as_deref(), Some("Lambo STO"));
        assert_eq!(clean_latin("Lambo!"), None);
        assert_eq!(clean_latin("لمبو"), None);
        assert_eq!(clean_link("").as_deref(), Some(""));
        assert_eq!(
            clean_link(" https://www.gta5-mods.com/vehicles/sian ").as_deref(),
            Some("https://www.gta5-mods.com/vehicles/sian")
        );
        assert_eq!(
            clean_link("http://example.com").as_deref(),
            Some("http://example.com/")
        );
        for bad in [
            "javascript:alert(1)",
            "file:///C:/x",
            "ftp://example.com/x",
            "https://user:pw@example.com/",
            "https://exa mple.com",
            "C:\\Users\\x",
            "www.example.com",
        ] {
            assert_eq!(clean_link(bad), None, "{bad}");
        }
        assert_eq!(
            clean_link(&format!("https://e.com/{}", "a".repeat(MAX_LINK))),
            None
        );
        assert_eq!(web_link(""), None);
        assert_eq!(
            web_link("https://e.com/a").as_deref(),
            Some("https://e.com/a")
        );
    }

    #[test]
    fn a_car_list_goes_there_and_back_beside_an_invite() {
        let list = vec![
            car("adder", "لمبرقيني", "Lambo", "https://e.com/sian"),
            car("comet", "", "", ""),
        ];
        let code = encode(&list, 4096).unwrap();
        assert!(code.starts_with(PREFIX));
        let text = format!("DVRJ1.abc.def {code}\nthanks");
        assert_eq!(find(&text), list);
        assert!(find("DVRJ1.abc.def").is_empty());
        let mut forged = code.clone();
        let first = &code[PREFIX.len()..PREFIX.len() + 1];
        forged.replace_range(
            PREFIX.len()..PREFIX.len() + 1,
            if first == "A" { "B" } else { "A" },
        );
        assert!(find(&forged).is_empty());
        assert!(find(&format!("{PREFIX}!!!.aaaa")).is_empty());
        assert_eq!(encode(&[], 4096), None);
        assert_eq!(encode(&list, 10), None);
        let one = encode(&list, wrapped_len(2 + 1 + 5 + 1 + 16 + 1 + 5 + 1 + 18)).unwrap();
        assert_eq!(find(&one), list[..1]);
    }

    #[test]
    fn bad_entries_are_dropped_and_the_list_is_capped() {
        let mut list = vec![
            car("../x", "a", "", ""),
            car("adder", "a", "", "javascript:x"),
            car("comet", "b", "", ""),
            car("Comet", "c", "", ""),
        ];
        for i in 0..30 {
            list.push(car(&format!("car{i}"), "x", "", ""));
        }
        let kept = tidy(list);
        assert_eq!(kept.len(), MAX_CARS);
        assert_eq!(kept[0], car("comet", "b", "", ""));
        let json = to_json(&kept[..1]);
        assert_eq!(json, serde_json::json!([["comet", "b", "", ""]]));
        assert_eq!(from_json(&json), Some(kept[..1].to_vec()));
        assert_eq!(from_json(&serde_json::json!({"a": 1})), None);
        assert_eq!(
            from_json(&serde_json::json!([
                ["adder", "x", "bad!", ""],
                "x",
                ["comet"]
            ])),
            Some(vec![car("comet", "", "", "")])
        );
    }
}
