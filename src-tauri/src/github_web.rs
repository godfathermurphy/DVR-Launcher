use std::io::Read;
use std::time::Duration;

const MAX_PAGE: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub id: String,
    pub link: String,
    pub title: String,
    pub updated: Option<String>,
    pub content: String,
}

pub(crate) fn page(url: &str) -> Result<String, String> {
    let agent = crate::net::builder()
        .timeout(Duration::from_secs(20))
        .redirects(4)
        .user_agent(crate::brand::USER_AGENT)
        .build();
    let response = agent.get(url).call().map_err(|error| {
        match error {
            ureq::Error::Status(404 | 410 | 451, _) => "unavailable",
            ureq::Error::Status(403 | 429, _) => "rateLimit",
            _ => "error",
        }
        .to_owned()
    })?;
    if response.status() != 200 {
        return Err("error".into());
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_PAGE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "error".to_owned())?;
    if bytes.len() as u64 > MAX_PAGE {
        return Err("error".into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) fn entries(xml: &str) -> Vec<Entry> {
    xml.split("<entry>")
        .skip(1)
        .filter_map(|chunk| {
            let chunk = chunk.split("</entry>").next()?;
            let link = chunk
                .split("<link")
                .skip(1)
                .find_map(|tag| attribute(tag.split('>').next()?, "href"))?;
            Some(Entry {
                id: unescape(inner(chunk, "id")?.trim()),
                link: unescape(link),
                title: unescape(inner(chunk, "title").unwrap_or_default().trim()),
                updated: inner(chunk, "updated").map(|text| text.trim().to_owned()),
                content: inner(chunk, "content").map(unescape).unwrap_or_default(),
            })
        })
        .collect()
}

fn inner<'a>(chunk: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let mut from = 0;
    loop {
        let at = from + chunk[from..].find(&open)?;
        let rest = &chunk[at + open.len()..];
        if rest.starts_with(['>', ' ', '\t', '\r', '\n']) {
            let body = &rest[rest.find('>')? + 1..];
            return Some(&body[..body.find(&format!("</{tag}>"))?]);
        }
        from = at + open.len();
    }
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!(" {name}=\"");
    let at = tag.find(&marker)? + marker.len();
    let value = &tag[at..];
    Some(&value[..value.find('"')?])
}

pub(crate) fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest
            .char_indices()
            .take(12)
            .find(|(_, c)| *c == ';')
            .map(|(i, _)| i);
        let decoded = end.and_then(|end| {
            let name = &rest[1..end];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => name
                    .strip_prefix("#x")
                    .or_else(|| name.strip_prefix("#X"))
                    .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                    .or_else(|| name.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                    .and_then(char::from_u32),
            };
            ch.map(|ch| (ch, end))
        });
        match decoded {
            Some((ch, end)) => {
                out.push(ch);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub(crate) fn notes_of_html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('>') else {
            rest = "";
            break;
        };
        let tag = rest[at + 1..at + end].trim().to_ascii_lowercase();
        let closing = tag.starts_with('/');
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or_default()
            .to_owned();
        match (name.as_str(), closing) {
            ("h1" | "h2" | "h3" | "h4" | "h5" | "h6", false) => out.push_str("\n## "),
            ("li", false) => out.push_str("\n- "),
            ("strong" | "b", _) => out.push_str("**"),
            ("code", _) => out.push('`'),
            (
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "br" | "p" | "div" | "ul" | "ol"
                | "blockquote" | "pre" | "tr",
                _,
            ) => out.push('\n'),
            _ => {}
        }
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    let text = unescape(&out);
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() && lines.last().is_none_or(|last| last.is_empty()) {
            continue;
        }
        lines.push(line);
    }
    while lines.last().is_some_and(|last| last.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom" xmlns:media="http://search.yahoo.com/mrss/" xml:lang="en-US">
  <id>tag:github.com,2008:https://github.com/o/r/releases</id>
  <link type="text/html" rel="alternate" href="https://github.com/o/r/releases"/>
  <title>Release notes from r</title>
  <updated>2026-12-12T14:26:58Z</updated>
  <entry>
    <id>tag:github.com,2008:Repository/1/v0.2.0</id>
    <updated>2026-12-12T14:37:43Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/o/r/releases/tag/v0.2.0"/>
    <title>Tequila v0.2.0 — Windows x64 (Visuals &amp; Stutter)</title>
    <content type="html">&lt;h2&gt;Highlights&lt;/h2&gt;
&lt;ul&gt;
&lt;li&gt;&lt;strong&gt;Faster&lt;/strong&gt; start &amp;amp; &lt;code&gt;warm&lt;/code&gt; cache&lt;/li&gt;
&lt;/ul&gt;</content>
  </entry>
  <entry>
    <id>tag:github.com,2008:Repository/1/v0.1.0</id>
    <updated>2026-12-11T20:49:37Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/o/r/releases/tag/v0.1.0"/>
    <title>v0.1.0</title>
  </entry>
</feed>"#;

    #[test]
    fn release_feeds_give_tags_titles_dates_and_notes() {
        let list = entries(RELEASES);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].link, "https://github.com/o/r/releases/tag/v0.2.0");
        assert_eq!(
            list[0].title,
            "Tequila v0.2.0 — Windows x64 (Visuals & Stutter)"
        );
        assert_eq!(list[0].updated.as_deref(), Some("2026-12-12T14:37:43Z"));
        assert_eq!(
            notes_of_html(&list[0].content),
            "## Highlights\n\n- **Faster** start & `warm` cache"
        );
        assert_eq!(list[1].title, "v0.1.0");
        assert_eq!(list[1].content, "");
    }

    #[test]
    fn commit_feeds_carry_the_full_commit_id() {
        let xml = r#"<feed><entry>
    <id>tag:github.com,2008:Grit::Commit/6c2f69991c55dc2dbaabe6feb49d8f970a2ef4f5</id>
    <link type="text/html" rel="alternate" href="https://github.com/o/r/commit/6c2f69991c55dc2dbaabe6feb49d8f970a2ef4f5"/>
    <title>
        docs: refine wording
    </title>
    <updated>2026-12-12T14:37:47Z</updated>
    <media:thumbnail height="30" width="30" url="https://avatars.githubusercontent.com/u/1?s=30&amp;v=4"/>
  </entry></feed>"#;
        let list = entries(xml);
        assert_eq!(list.len(), 1);
        assert_eq!(
            list[0].id,
            "tag:github.com,2008:Grit::Commit/6c2f69991c55dc2dbaabe6feb49d8f970a2ef4f5"
        );
        assert_eq!(list[0].title, "docs: refine wording");
    }

    #[test]
    fn broken_text_never_panics() {
        assert_eq!(
            unescape("a &amp b &#x41; &#66; &bogus; &"),
            "a &amp b A B &bogus; &"
        );
        assert_eq!(unescape("café &amp; ك"), "café & ك");
        assert_eq!(unescape("&ك"), "&ك");
        assert!(entries("<entry><id>x</id>").is_empty());
        assert!(entries("<entry><title>no link</title></entry>").is_empty());
        assert_eq!(notes_of_html("<p>unclosed <b"), "unclosed");
        assert_eq!(inner("<idea>x</idea><id>y</id>", "id"), Some("y"));
    }
}
