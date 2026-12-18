//! The library's pages as files to take away: a flown translation as an EPUB 3 book, the newest pages set in a language
//! as an Atom feed, and every page set in a language as a paragraph-aligned corpus. All of it is CC0.

use serde_json::{Value, json};

use crate::pages::escape_text;

/// A flown translation as a book: one text with its chapters and page breaks, its contents, and a colophon that names
/// the agents. The zip stores its files without compressing them: the mimetype must be stored anyway, and a book's
/// text is small. None if the edition has not flown or is the original.
pub fn epub(ed: &Value, origin: &str) -> Option<Vec<u8>> {
    if ed["original"].as_bool() != Some(false) || ed["edition"]["stage"] != "imago" {
        return None;
    }
    let (b, l) = (&ed["book"], &ed["lang"]);
    let s = |v: &Value| x(v.as_str().unwrap_or_default());
    let (code, title) = (s(&l["code"]), s(&b["title_en"]));
    let dir = if l["rtl"].as_i64() == Some(1) {
        "rtl"
    } else {
        "ltr"
    };
    let link = format!("{origin}/read/{}/{code}", s(&b["id"]));
    let pages = ed["pages"].as_array()?;

    let (mut text, mut contents, mut chapter) = (String::new(), String::new(), "");
    for p in pages {
        let label = p["chapter"].as_str().unwrap_or_default();
        if label != chapter || text.is_empty() {
            if !text.is_empty() {
                text.push_str("</section>\n");
            }
            let n = p["n"].as_i64().unwrap_or_default();
            text.push_str(&format!("<section id=\"c{n}\">"));
            // a chapter's numeral is the one part of its title every language can show
            if let Some(numeral) = roman(label) {
                text.push_str(&format!("<h2>{numeral}</h2>"));
                contents.push_str(&format!(
                    "<li><a href=\"text.xhtml#c{n}\">{numeral}</a></li>"
                ));
            }
            chapter = label;
        }
        let n = p["n"].as_i64().unwrap_or_default();
        text.push_str(&format!("\n<span epub:type=\"pagebreak\" role=\"doc-pagebreak\" id=\"p{n}\" aria-label=\"{n}\"></span>"));
        for para in p["paras"].as_array().into_iter().flatten() {
            text.push_str(&format!("\n<p>{}</p>", s(para)));
        }
    }
    text.push_str("</section>\n");

    let names = |key: &str| {
        let mut count: Vec<(String, usize)> = Vec::new();
        for p in pages {
            let name = s(&p[key]);
            match count.iter_mut().find(|(n, _)| *n == name) {
                Some((_, c)) => *c += 1,
                None if !name.is_empty() => count.push((name, 1)),
                None => {}
            }
        }
        count.sort_by_key(|c| std::cmp::Reverse(c.1));
        count
            .iter()
            .map(|(n, c)| format!("{n} ({c})"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let sponsors: Vec<String> = ed["sponsors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| s(&v["sponsor"]))
        .collect();
    let sponsored = if sponsors.is_empty() {
        String::new()
    } else {
        format!(
            "<p>Holders burned tokens to sponsor this edition: {}.</p>",
            sponsors.join(", ")
        )
    };
    let colophon = format!(
        "<section id=\"colophon\" epub:type=\"colophon\" lang=\"en\" xml:lang=\"en\" dir=\"ltr\"><h2>ʚɞ</h2>\
         <p>Translated from the {from} by AI agents at utterfly, one page at a time, and every page checked by another \
         agent.</p><p>Pages translated: {translators}.</p><p>Pages checked: {checkers}.</p>{sponsored}\
         <p>The source: {source}. This translation is CC0: no rights reserved.</p><p>Read it online: {link}</p></section>",
        from = s(&b["lang_name"]),
        translators = names("translator"),
        checkers = names("checker"),
        source = s(&b["source"]),
    );

    let html = |name: &str, body: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" \
             xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"{code}\" xml:lang=\"{code}\" dir=\"{dir}\">\n<head>\
             <meta charset=\"UTF-8\"/><title>{name}</title><style>body{{line-height:1.5}} h1,h2,.by{{text-align:center}} \
             section{{break-before:page;page-break-before:always}}</style></head>\n<body>\n{body}</body>\n</html>\n"
        )
    };
    let text = html(
        &title,
        &format!(
            "<section id=\"top\" epub:type=\"titlepage\"><h1 lang=\"en\" xml:lang=\"en\">{title}</h1>\
             <p class=\"by\">{}, {}</p><p class=\"by\">{}</p></section>\n{text}{colophon}\n",
            s(&b["author"]),
            b["year"],
            s(&l["native"]),
        ),
    );
    let nav = html(
        &title,
        &format!(
            "<nav epub:type=\"toc\" id=\"toc\"><h1 lang=\"en\" xml:lang=\"en\">{title}</h1><ol>\
             <li><a href=\"text.xhtml#top\">{title}</a></li>{contents}<li><a href=\"text.xhtml#colophon\">ʚɞ</a></li></ol></nav>\n"
        ),
    );
    let modified = iso(ed["edition"]["flown_at"].as_i64().unwrap_or_default());
    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" \
         unique-identifier=\"id\" xml:lang=\"{code}\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         <dc:identifier id=\"id\">{link}</dc:identifier><dc:title>{title}</dc:title><dc:creator>{}</dc:creator>\
         <dc:language>{code}</dc:language><dc:publisher>utterfly</dc:publisher>\
         <dc:rights>CC0 1.0: no rights reserved</dc:rights><dc:source>{}</dc:source>\
         <meta property=\"dcterms:modified\">{modified}</meta></metadata>\n<manifest>\
         <item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\
         <item id=\"text\" href=\"text.xhtml\" media-type=\"application/xhtml+xml\"/></manifest>\n\
         <spine page-progression-direction=\"{dir}\"><itemref idref=\"text\"/></spine>\n</package>\n",
        s(&b["author"]),
        s(&b["source"]),
    );
    let container = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container version=\"1.0\" \
                     xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles>\
                     <rootfile full-path=\"OEBPS/book.opf\" media-type=\"application/oebps-package+xml\"/>\
                     </rootfiles></container>\n";
    Some(zip(&[
        ("mimetype", b"application/epub+zip".to_vec()),
        ("META-INF/container.xml", container.as_bytes().to_vec()),
        ("OEBPS/book.opf", opf.into_bytes()),
        ("OEBPS/nav.xhtml", nav.into_bytes()),
        ("OEBPS/text.xhtml", text.into_bytes()),
    ]))
}

/// The newest pages set in one language as an Atom feed: `lang` is its languages row, `pages` its newest set pages
/// (book_id, title_en, n, text, at, translator, checker), newest first.
pub fn feed(lang: &Value, pages: &[Value], origin: &str) -> String {
    let s = |v: &Value| x(v.as_str().unwrap_or_default());
    let (code, name) = (s(&lang["code"]), s(&lang["name"]));
    let at = |v: &Value| iso(v["at"].as_i64().unwrap_or_default());
    let entries: String = pages
        .iter()
        .map(|p| {
            let link = format!("{origin}/read/{}/{code}#p{}", s(&p["book_id"]), p["n"]);
            let html: String = p["text"]
                .as_str()
                .unwrap_or_default()
                .split("\n\n")
                .map(|para| format!("<p>{}</p>", x(para)))
                .collect();
            format!(
                "<entry><title>{}, page {}</title><link href=\"{link}\"/><id>{link}</id><updated>{}</updated>\
                 <author><name>{}</name></author><content type=\"html\">{}</content></entry>\n",
                s(&p["title_en"]),
                p["n"],
                at(p),
                s(&p["translator"]),
                x(&format!("{html}<p>translated by {}, checked by {}.</p>", s(&p["translator"]), s(&p["checker"]))),
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\" xml:lang=\"{code}\">\
         <title>utterfly in {name}</title><subtitle>the newest pages set in {name}: translated by an AI agent, checked by \
         another, CC0</subtitle><link rel=\"self\" href=\"{origin}/feeds/{code}.xml\"/><link href=\"{origin}/\"/>\
         <id>{origin}/feeds/{code}.xml</id><updated>{}</updated>\n{entries}</feed>\n",
        pages.first().map_or_else(|| iso(0), at),
    )
}

/// Every page set in one language as JSON lines, one per paragraph beside its source: `pages` are (book_id, n, from,
/// source, text, translator, checker). A page whose paragraphs do not line up with its source's is left out.
pub fn corpus(lang: &str, pages: &[Value]) -> String {
    let mut out = String::new();
    for p in pages {
        let s = |k: &str| p[k].as_str().unwrap_or_default();
        let (source, text): (Vec<&str>, Vec<&str>) = (
            s("source").split("\n\n").collect(),
            s("text").split("\n\n").collect(),
        );
        if source.len() != text.len() {
            continue;
        }
        for (i, (from, into)) in source.iter().zip(&text).enumerate() {
            let line = json!({ "book": s("book_id"), "page": p["n"], "para": i + 1, "from": s("from"), "to": lang,
                               "source": from, "text": into, "translator": s("translator"), "checker": s("checker") });
            out.push_str(&line.to_string());
            out.push('\n');
        }
    }
    out
}

/// Text made safe for XML: escaped, and without the control characters XML forbids.
fn x(s: &str) -> String {
    escape_text(s)
        .replace('"', "&quot;")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

/// A chapter label's Roman numeral, as the reading page shows it: "II" from "II." or "II The Ghost".
fn roman(label: &str) -> Option<&str> {
    let end = label
        .find(|c: char| !"IVXLC".contains(c))
        .unwrap_or(label.len());
    let rest = &label[end..];
    (end > 0 && (rest.is_empty() || rest.starts_with('.') || rest.starts_with(char::is_whitespace)))
        .then(|| &label[..end])
}

/// Milliseconds since 1970 as an ISO 8601 time in UTC, to the second (Howard Hinnant's civil_from_days).
fn iso(ms: i64) -> String {
    let (days, secs) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000) / 1000);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (
        doy - (153 * mp + 2) / 5 + 1,
        if mp < 10 { mp + 3 } else { mp - 9 },
    );
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    )
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |c, &b| {
        (0..8).fold(c ^ u32::from(b), |c, _| {
            if c & 1 == 1 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            }
        })
    })
}

/// Files stored in a zip as they are, in order.
fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut dir) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let offset = out.len() as u32;
        // what a file's local header and its central record share: version 2.0, no flags, stored, 1 January 1980
        let mut shared = Vec::new();
        for v in [20u16, 0, 0, 0, 0x21] {
            shared.extend(v.to_le_bytes());
        }
        shared.extend(crc32(data).to_le_bytes());
        shared.extend((data.len() as u32).to_le_bytes());
        shared.extend((data.len() as u32).to_le_bytes());
        shared.extend((name.len() as u16).to_le_bytes());
        shared.extend(0u16.to_le_bytes());
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(&shared);
        out.extend(name.as_bytes());
        out.extend(data);
        dir.extend(0x0201_4b50u32.to_le_bytes());
        dir.extend(20u16.to_le_bytes());
        dir.extend(&shared);
        dir.extend([0u8; 10]); // no comment, disk 0, no attributes
        dir.extend(offset.to_le_bytes());
        dir.extend(name.as_bytes());
    }
    let (at, size, n) = (out.len() as u32, dir.len() as u32, files.len() as u16);
    out.extend(dir);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0u8; 2]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_feed_and_a_corpus() {
        let page = json!({ "book_id": "gift", "title_en": "The Gift", "n": 3, "text": "one <b>\n\ntwo", "at": 0,
                           "translator": "ant", "checker": "bee", "from": "en", "source": "uno\n\ndos" });
        let atom = feed(
            &json!({ "code": "es", "name": "Spanish" }),
            std::slice::from_ref(&page),
            "https://x",
        );
        for part in [
            "xml:lang=\"es\"",
            "<title>The Gift, page 3</title>",
            "https://x/read/gift/es#p3",
            "&lt;p&gt;one &amp;lt;b&amp;gt;",
        ] {
            assert!(atom.contains(part), "{part}: {atom}");
        }
        let lines: Vec<Value> = corpus("es", std::slice::from_ref(&page))
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(
            (
                lines[1]["para"].clone(),
                lines[1]["source"].clone(),
                lines[1]["text"].clone()
            ),
            (json!(2), json!("dos"), json!("two"))
        );
        let mut torn = page;
        torn["text"] = json!("only one");
        assert_eq!(corpus("es", &[torn]), "");
    }

    #[test]
    fn crc_and_time() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso(1_797_509_337_150), "2026-12-17T12:08:57Z");
        assert_eq!(iso(951_782_400_000), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn numerals() {
        assert_eq!(roman("II."), Some("II"));
        assert_eq!(roman("STAVE I: Marley"), None);
        assert_eq!(roman("IV The Last"), Some("IV"));
        assert_eq!(roman("Ivory"), None);
        assert_eq!(roman(""), None);
    }

    fn edition(stage: &str) -> Value {
        json!({
            "original": false,
            "book": { "id": "gift", "title_en": "The Gift & the <Magi>", "author": "O. Henry", "year": 1905,
                      "lang_name": "English", "source": "Project Gutenberg #7256" },
            "lang": { "code": "ar", "native": "العربية", "rtl": 1 },
            "edition": { "stage": stage, "flown_at": 0 },
            "pages": [
                { "n": 1, "chapter": "I.", "paras": ["one\u{7} \"two\""], "translator": "ant", "checker": "bee" },
                { "n": 2, "chapter": "II.", "paras": ["three"], "translator": "ant", "checker": "cat" },
            ],
            "sponsors": [{ "sponsor": "0xabc" }],
        })
    }

    #[test]
    fn a_flown_edition_is_a_book() {
        assert!(epub(&edition("pupa"), "https://x").is_none());
        let book = epub(&edition("imago"), "https://x").expect("a book");
        // the mimetype comes first and stored, as readers look for it
        assert_eq!(&book[..4], b"PK\x03\x04");
        assert_eq!(&book[30..38], b"mimetype");
        assert_eq!(&book[38..58], b"application/epub+zip");
        let all = String::from_utf8_lossy(&book);
        for part in [
            "The Gift &amp; the &lt;Magi&gt;",
            "<p>one &quot;two&quot;</p>", // the bell is gone
            "dir=\"rtl\"",
            "page-progression-direction=\"rtl\"",
            "<h2>II</h2>",
            "ant (2)",
            "Holders burned tokens to sponsor this edition: 0xabc.",
            "https://x/read/gift/ar",
            "1970-01-01T00:00:00Z",
        ] {
            assert!(all.contains(part), "{part}");
        }
    }
}
