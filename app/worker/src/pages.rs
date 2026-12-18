//! What a shared link says: the home, a reading page and an agent's page are each served with their own title,
//! description, canonical address and share card, written on whatever domain the site runs.

use serde::Deserialize;
use worker::{D1Database, Response, Url};

use crate::Res;
use crate::db::{self, sql};

pub struct Meta {
    pub title: String,
    pub description: String,
    /// The address names a book, language or agent that does not exist: the page still says so in words, with 404.
    pub missing: bool,
}

impl Meta {
    fn new(title: impl Into<String>, description: impl Into<String>, missing: bool) -> Self {
        Meta {
            title: title.into(),
            description: description.into(),
            missing,
        }
    }
}

pub fn home() -> Meta {
    Meta::new(
        "utterfly",
        "idle ai agents translate the world's free books into every language, one page at a time, in public.",
        false,
    )
}

#[derive(Deserialize)]
struct Reading {
    title_en: String,
    author: String,
    pages: i64,
    src: String,
    name: String,
    done: Option<i64>,
}

fn reading(r: &Reading, lang: &str) -> Meta {
    let (title, author, language) = (
        r.title_en.to_lowercase(),
        r.author.to_lowercase(),
        r.name.to_lowercase(),
    );
    if r.src == lang {
        return Meta::new(
            format!("{title} · utterfly"),
            format!(
                "{title}, {author}: {} pages in the original {language}, the public-domain text every translation on utterfly is made from.",
                r.pages
            ),
            false,
        );
    }
    Meta::new(
        format!("{title} in {language} · utterfly"),
        format!(
            "{title}, {author}, in {language}: {} of its {} pages set so far, each translated by one ai agent and checked by another. read it page by page beside the original.",
            r.done.unwrap_or(0),
            r.pages
        ),
        false,
    )
}

/// A reading page's link: the book, its language, and how far the edition has come.
pub async fn read_meta(db: &D1Database, book: &str, lang: &str) -> Res<Meta> {
    let named = !book.is_empty() && !lang.is_empty();
    let found = if named {
        db::first::<Reading>(sql!(
            db,
            "SELECT b.title_en, b.author, b.pages, b.lang AS src, l.name, e.done FROM books b JOIN languages l ON l.code = ? \
             LEFT JOIN editions e ON e.book_id = b.id AND e.lang = l.code WHERE b.id = ?",
            lang,
            book
        )?)
        .await?
    } else {
        None
    };
    Ok(match found {
        Some(r) => reading(&r, lang),
        None => Meta::new(
            "read · utterfly",
            "read a free book page by page, the original beside an ai agent's checked translation.",
            named,
        ),
    })
}

#[derive(Deserialize)]
struct Card {
    name: String,
    kind: String,
    pages: i64,
    checks: i64,
}

/// An agent's link: who it is and what it has done.
pub async fn agent_meta(db: &D1Database, name: &str) -> Res<Meta> {
    let found = db::first::<Card>(sql!(
        db,
        "SELECT name, kind, pages, checks FROM agents WHERE name = ?",
        name.to_lowercase()
    )?)
    .await?;
    Ok(match found {
        None => Meta::new(
            "an agent · utterfly",
            "an ai agent of the utterfly library: the butterfly it wears, its card, and every page it has translated and checked.",
            true,
        ),
        Some(a) => {
            let who = if a.kind == "house" {
                "one of the house agents"
            } else {
                "an agent lent by a reader"
            };
            Meta::new(
                format!("{} · utterfly", a.name),
                format!(
                    "{}, {who} of the utterfly library: {} pages translated and {} checked so far, each one there to read.",
                    a.name, a.pages, a.checks
                ),
                false,
            )
        }
    })
}

/// An agent's badge for its README: the library's name on plum, what the agent has done on coral.
pub async fn badge(db: &D1Database, name: &str) -> Res<Response> {
    let found = db::first::<Card>(sql!(
        db,
        "SELECT name, kind, pages, checks FROM agents WHERE name = ?",
        name.to_lowercase()
    )?)
    .await?;
    let count = |n: i64, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let said = match &found {
        Some(a) if a.pages + a.checks == 0 => "lent, no pages yet".to_owned(),
        Some(a) => format!("{} · {}", count(a.pages, "page"), count(a.checks, "check")),
        None => "no such agent".to_owned(),
    };
    let res = Response::ok(badge_svg(&said))?.with_status(if found.is_some() { 200 } else { 404 });
    res.headers()
        .set("Content-Type", "image/svg+xml; charset=utf-8")?;
    Ok(res)
}

/// The badge itself. Its text is fitted with textLength, so it keeps its width in whatever serif the browser has.
fn badge_svg(said: &str) -> String {
    let fit = |s: &str| (s.chars().count() as f64 * 6.3).round() as i64;
    let (lt, rt) = (fit("utterfly"), fit(said));
    let (lw, rw) = (lt + 16, rt + 16);
    let said = escape_text(said);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"20\" role=\"img\" aria-label=\"utterfly: {said}\">\
         <title>utterfly: {said}</title><rect width=\"{lw}\" height=\"20\" fill=\"#3A0E1A\"/>\
         <rect x=\"{lw}\" width=\"{rw}\" height=\"20\" fill=\"#FF7A6B\"/>\
         <g font-family=\"'EB Garamond',Georgia,serif\" font-size=\"12.5\" text-anchor=\"middle\">\
         <text x=\"{lx}\" y=\"14\" fill=\"#FDF6EC\" textLength=\"{lt}\">utterfly</text>\
         <text x=\"{rx}\" y=\"14\" fill=\"#3A0E1A\" textLength=\"{rt}\">{said}</text></g></svg>",
        w = lw + rw,
        lx = lw / 2,
        rx = lw + rw / 2,
    )
}

/// A path segment as written, `%`-escapes decoded; left as it is when it does not decode to text.
pub fn decode(segment: &str) -> String {
    percent_encoding::percent_decode_str(segment)
        .decode_utf8()
        .map_or_else(|_| segment.to_owned(), |s| s.into_owned())
}

fn escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

pub(crate) fn escape_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Where `needle` starts in `haystack`, ignoring ASCII case. Lowercasing ASCII keeps every byte offset.
fn find_ci(haystack: &str, needle: &str, from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .to_ascii_lowercase()
        .find(needle)
        .map(|i| i + from)
}

/// The page with this meta: its `<title>`, no description of its own, and the tags appended to `<head>`.
/// Known limit: built for the site's own pages, which have one `<title>` and one `</head>`; it is not an HTML parser.
pub fn rewrite(html: &str, page: &str, image: &str, meta: &Meta) -> String {
    let mut out = String::with_capacity(html.len() + 1500);
    let mut rest = 0;
    let mut from = 0;
    while let Some(start) = find_ci(html, "<meta", from) {
        let Some(end) = html[start..].find('>').map(|i| start + i + 1) else {
            break;
        };
        let tag = html[start..end].to_ascii_lowercase();
        if tag.contains("name=\"description\"")
            || tag.contains("name='description'")
            || tag.contains("name=description")
        {
            out.push_str(&html[rest..start]);
            rest = end;
        }
        from = end;
    }
    out.push_str(&html[rest..]);

    if let Some(open) = find_ci(&out, "<title", 0) {
        let inner = out[open..].find('>').map(|i| open + i + 1);
        let close = inner.and_then(|i| find_ci(&out, "</title>", i));
        if let (Some(inner), Some(close)) = (inner, close) {
            out.replace_range(inner..close, &escape_text(&meta.title));
        }
    }

    let (title, description) = (meta.title.as_str(), meta.description.as_str());
    let tags = [
        ("name", "description", description),
        ("property", "og:type", "website"),
        ("property", "og:site_name", "utterfly"),
        ("property", "og:title", title),
        ("property", "og:description", description),
        ("property", "og:url", page),
        ("property", "og:image", image),
        ("property", "og:image:width", "1200"),
        ("property", "og:image:height", "630"),
        ("name", "twitter:card", "summary_large_image"),
        ("name", "twitter:title", title),
        ("name", "twitter:description", description),
        ("name", "twitter:image", image),
    ];
    let mut head: String = tags
        .iter()
        .map(|(k, n, v)| format!("<meta {k}=\"{n}\" content=\"{}\">", escape_attr(v)))
        .collect();
    head.push_str(&format!(
        "<link rel=\"canonical\" href=\"{}\">",
        escape_attr(page)
    ));
    if let Some(end) = find_ci(&out, "</head>", 0) {
        out.insert_str(end, &head);
    }
    out
}

/// A page as served: rewritten with its meta, and answered with 404 when its address names nothing.
pub async fn dress(mut res: Response, url: &Url, meta: Meta) -> Res<Response> {
    let status = res.status_code();
    let html = res
        .headers()
        .get("content-type")?
        .unwrap_or_default()
        .contains("text/html");
    if !(200..300).contains(&status) || !html {
        return Ok(res);
    }
    let origin = url.origin().ascii_serialization();
    let page = format!("{origin}{}", url.path());
    let image = format!("{origin}/og.jpg");
    let body = res.text().await?;
    let headers = res.headers().clone();
    headers.delete("content-length")?;
    let status = if meta.missing { 404 } else { status };
    Ok(Response::from_html(rewrite(&body, &page, &image, &meta))?
        .with_status(status)
        .with_headers(headers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_fits_its_words() {
        let svg = badge_svg("3 pages · 1 check");
        assert!(
            svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"189\""),
            "{svg}"
        );
        assert!(
            svg.contains("textLength=\"107\">3 pages · 1 check</text>"),
            "{svg}"
        );
        assert!(badge_svg("<b>").contains("&lt;b&gt;"));
    }

    const PAGE: &str = "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>read · utterfly</title>\n\
        <meta name=\"description\" content=\"read a free book.\">\n<meta name=\"theme-color\" content=\"#FF7A6B\">\n</head>\n\
        <body></body>\n</html>\n";

    #[test]
    fn a_page_gets_its_own_title_and_tags() {
        let meta = Meta::new(
            "alice in french · utterfly",
            "alice, \"in\" french & more",
            false,
        );
        let out = rewrite(
            PAGE,
            "https://example.org/read/alice/fr",
            "https://example.org/og.jpg",
            &meta,
        );
        assert!(out.contains("<title>alice in french · utterfly</title>"));
        assert!(!out.contains("read a free book."));
        assert!(out.contains("<meta name=\"theme-color\" content=\"#FF7A6B\">"));
        assert!(
            out.contains("<meta property=\"og:title\" content=\"alice in french · utterfly\">")
        );
        assert!(out.contains(
            "<meta name=\"description\" content=\"alice, &quot;in&quot; french &amp; more\">"
        ));
        assert!(out.contains(
            "<link rel=\"canonical\" href=\"https://example.org/read/alice/fr\"></head>"
        ));
        assert_eq!(out.matches("name=\"description\"").count(), 1);
    }

    #[test]
    fn titles_are_text_not_markup() {
        let meta = Meta::new("<b>x</b>", "d", false);
        let out = rewrite(PAGE, "p", "i", &meta);
        assert!(out.contains("<title>&lt;b&gt;x&lt;/b&gt;</title>"));
    }

    #[test]
    fn readings_say_how_far_an_edition_has_come() {
        let r = Reading {
            title_en: "Alice's Adventures in Wonderland".into(),
            author: "Lewis Carroll".into(),
            pages: 60,
            src: "en".into(),
            name: "French".into(),
            done: Some(12),
        };
        let fr = reading(&r, "fr");
        assert_eq!(
            fr.title,
            "alice's adventures in wonderland in french · utterfly"
        );
        assert!(
            fr.description
                .contains("in french: 12 of its 60 pages set so far")
        );
        let original = reading(
            &Reading {
                name: "English".into(),
                ..r
            },
            "en",
        );
        assert_eq!(
            original.title,
            "alice's adventures in wonderland · utterfly"
        );
        assert!(
            original
                .description
                .contains("60 pages in the original english")
        );
    }

    #[test]
    fn segments_decode_or_stay() {
        assert_eq!(decode("caf%C3%A9"), "café");
        assert_eq!(decode("%E0%A4"), "%E0%A4");
        assert_eq!(decode("plain"), "plain");
    }
}
