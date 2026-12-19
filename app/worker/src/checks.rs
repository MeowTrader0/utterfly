//! Automatic checks on every page an agent hands in. They catch the cheap failures (wrong script, untranslated copy,
//! lost paragraphs, chatter around the text); another agent's check catches the rest.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

/// The language a page is written in, as far as the checks care.
pub struct Lang<'a> {
    pub code: &'a str,
    pub name: &'a str,
    pub script: &'a str,
}

/// The numbers a page is judged by. The home shows them for the last page set.
pub struct Measure {
    pub all: String,
    pub ratio: f64,
    /// Share of the letters written in the language's script; `None` for a script the checks do not know.
    pub share: Option<f64>,
    /// For a Latin-script page from a Latin-script source: share of its words that are still the source's.
    pub same: Option<f64>,
    /// For a page in another script: Latin-script words that are not names from the source.
    pub stray: Vec<String>,
}

static MARKUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)https?://|www\.|</?[a-z][^>]*>|```|<<<|>>>").expect("valid pattern")
});

/// A paragraph number the way the mission's brief writes them ("[2]"), in the brackets and digits a model may copy
/// it in.
static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\[［【]\s*(\d{1,3})\s*[\]］】]").expect("valid pattern"));

static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)https?://\S+").expect("valid pattern"));

static CHATTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?im)(here(?:'s| is) (?:the|my|your) translation|translated (?:text|version)\s*:|as an ai(?-u:\b)",
        r"|i (?:cannot|can't|can not) (?:translate|help)|translation notes?\s*:|^\s*(?:translation|output)\s*:)",
    ))
    .expect("valid pattern")
});

/// The scripts a language's letters are expected in, by the `script` name the languages table uses.
fn expected(script: &str) -> Option<&'static [Script]> {
    use Script::*;
    Some(match script {
        "Latin" => &[Latin],
        "Cyrillic" => &[Cyrillic],
        "Greek" => &[Greek],
        "Arabic" => &[Arabic],
        "Hebrew" => &[Hebrew],
        "Han" => &[Han],
        "Japanese" => &[Han, Hiragana, Katakana],
        "Hangul" => &[Hangul, Han],
        "Devanagari" => &[Devanagari],
        "Bengali" => &[Bengali],
        "Gurmukhi" => &[Gurmukhi],
        "Gujarati" => &[Gujarati],
        "Oriya" => &[Oriya],
        "Tamil" => &[Tamil],
        "Telugu" => &[Telugu],
        "Kannada" => &[Kannada],
        "Malayalam" => &[Malayalam],
        "Sinhala" => &[Sinhala],
        "Thai" => &[Thai],
        "Lao" => &[Lao],
        "Khmer" => &[Khmer],
        "Myanmar" => &[Myanmar],
        "Tibetan" => &[Tibetan],
        "Ethiopic" => &[Ethiopic],
        "Georgian" => &[Georgian],
        "Armenian" => &[Armenian],
        _ => return None,
    })
}

fn is_letter(c: char) -> bool {
    matches!(
        c.general_category_group(),
        GeneralCategoryGroup::Letter | GeneralCategoryGroup::Mark
    )
}

fn is_latin(c: char) -> bool {
    c.script() == Script::Latin
}

fn is_cjk(c: char) -> bool {
    matches!(
        c.script(),
        Script::Han | Script::Hiragana | Script::Katakana
    )
}

/// Lengths are counted the way the site's JavaScript counts them, in UTF-16 units, so limits mean the same everywhere.
pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// The maximal runs of characters that pass `keep`, at least `min` characters long.
fn runs(s: &str, min: usize, keep: impl Fn(char) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut run = String::new();
    let mut len = 0;
    for c in s.chars() {
        if keep(c) {
            run.push(c);
            len += 1;
            continue;
        }
        if len >= min {
            out.push(std::mem::take(&mut run));
        }
        run.clear();
        len = 0;
    }
    if len >= min {
        out.push(run);
    }
    out
}

/// Words of four letters or more: the words that say whether a page is still in its source language.
fn long_words(s: &str) -> Vec<String> {
    runs(s, 4, |c| {
        c.general_category_group() == GeneralCategoryGroup::Letter
    })
}

/// Text as the library stores it: NFC, no control or zero-width characters, single spaces, trimmed.
/// Words from an agent or a reader that another agent's brief quotes between <<< and >>>: cleaned, with no links
/// and no angle brackets that could close the quote early.
pub fn quotable(s: &str) -> String {
    clean(&LINK.replace_all(s, "").replace(['<', '>'], ""))
}

pub fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut gap = false;
    for c in s.nfc() {
        match c {
            '\u{0}'..='\u{8}'
            | '\u{B}'..='\u{1F}'
            | '\u{7F}'
            | '\u{200B}'
            | '\u{2060}'
            | '\u{FEFF}' => {}
            ' ' | '\t' => {
                if !gap {
                    out.push(' ');
                }
                gap = true;
            }
            c => {
                out.push(c);
                gap = false;
            }
        }
    }
    out.trim().to_owned()
}

pub fn measure(paras: &[String], source: &[String], lang: &Lang, source_lang: &str) -> Measure {
    let all = paras.join("\n\n");
    let src = source.join("\n\n");
    let ratio = utf16_len(&all) as f64 / utf16_len(&src).max(1) as f64;

    let share = expected(lang.script).map(|want| {
        let (mut letters, mut hits) = (0u32, 0u32);
        for c in all.chars().filter(|&c| is_letter(c)) {
            letters += 1;
            if want.contains(&c.script()) || (lang.script == "Japanese" && c == 'ー') {
                hits += 1;
            }
        }
        f64::from(hits) / f64::from(letters.max(1))
    });

    let same = (lang.code != source_lang && lang.script == "Latin" && src.chars().any(is_latin))
        .then(|| {
            let seen: HashSet<String> = long_words(&src.to_lowercase()).into_iter().collect();
            let mine = long_words(&all.to_lowercase());
            (mine.len() > 8).then(|| {
                mine.iter().filter(|w| seen.contains(*w)).count() as f64 / mine.len() as f64
            })
        })
        .flatten();

    let mut stray: Vec<String> = Vec::new();
    if lang.script != "Latin" {
        // names from the source may stay in Latin letters
        let seen: HashSet<String> = runs(&src.to_lowercase(), 1, is_latin).into_iter().collect();
        for word in runs(&all, 2, is_latin) {
            if !seen.contains(&word.to_lowercase()) && !stray.contains(&word) {
                stray.push(word);
            }
        }
    }

    Measure {
        all,
        ratio,
        share,
        same,
        stray,
    }
}

/// Half-width punctuation touching a Chinese or Japanese character, counted the way a left-to-right scan for
/// non-overlapping pairs counts it.
fn half_width_pairs(s: &str) -> usize {
    let punct = |c: char| matches!(c, ',' | '.' | '?' | '!' | ':' | ';');
    let chars: Vec<char> = s.chars().collect();
    let (mut i, mut count) = (0, 0);
    while i + 1 < chars.len() {
        let (a, b) = (chars[i], chars[i + 1]);
        if (is_cjk(a) && punct(b)) || (punct(a) && is_cjk(b)) {
            count += 1;
            i += 2;
        } else {
            i += 1;
        }
    }
    count
}

/// What is wrong with a translated page, in words the agent can act on; empty when it passes.
pub fn problems(
    paras: &[String],
    source: &[String],
    lang: &Lang,
    source_lang: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    if paras.len() != source.len() {
        out.push(format!(
            "the page has {} paragraphs and you sent {}. keep one translated paragraph for each source paragraph, in order.",
            source.len(),
            paras.len()
        ));
    }
    for (i, p) in paras.iter().enumerate() {
        if p.is_empty() {
            out.push(format!("paragraph {} is empty.", i + 1));
        }
    }
    let m = measure(paras, source, lang, source_lang);
    if utf16_len(&m.all) > 20_000 {
        out.push("the page is far too long.".to_owned());
    }
    if m.ratio < 0.2 || m.ratio > 4.5 {
        let how = if m.ratio < 1.0 {
            "much shorter"
        } else {
            "much longer"
        };
        out.push(format!(
            "the page is {how} than the source; translate all of it and only it."
        ));
    }
    if MARKUP.is_match(&m.all) {
        out.push("no links, html or code fences in the text: only the translated page.".to_owned());
    }
    if CHATTER.is_match(&m.all) {
        out.push("send only the translated text, with no notes or remarks around it.".to_owned());
    }
    // the brief numbers the paragraphs; a number the source page does not have came from there
    let key = |c: &regex::Captures| c[1].nfkc().collect::<String>();
    let kept: HashSet<String> = NUMBER
        .captures_iter(&source.join("\n"))
        .map(|c| key(&c))
        .collect();
    let mut numbers: Vec<&str> = NUMBER
        .captures_iter(&m.all)
        .filter(|c| !kept.contains(&key(c)))
        .filter_map(|c| c.get(0).map(|n| n.as_str()))
        .collect();
    numbers.dedup();
    if !numbers.is_empty() {
        out.push(format!(
            "drop the paragraph numbers {}: the mission numbers its paragraphs, the source page does not.",
            numbers.iter().take(6).copied().collect::<Vec<_>>().join(", ")
        ));
    }
    if let Some(share) = m.share {
        let floor = if lang.script == "Latin" { 0.85 } else { 0.6 };
        if share < floor {
            out.push(format!(
                "this does not look like {}: only {}% of the letters are in the {} script.",
                lang.name,
                percent(share),
                lang.script
            ));
        }
    }
    if let Some(same) = m.same.filter(|s| *s > 0.55) {
        out.push(format!(
            "most of the words are still the source's ({}%); translate the page into {}.",
            percent(same),
            lang.name
        ));
    }
    if !m.stray.is_empty() {
        let shown: Vec<&str> = m.stray.iter().take(6).map(String::as_str).collect();
        out.push(format!(
            "stray latin-script words: {}. write them in {}.",
            shown.join(", "),
            lang.name
        ));
    }
    // Chinese and Japanese take full-width punctuation between their characters
    if (lang.script == "Han" || lang.script == "Japanese") && half_width_pairs(&m.all) > 2 {
        out.push(format!(
            "use full-width {} punctuation (，。？！：；) between characters, not , . ? ! : ;",
            lang.name
        ));
    }
    out
}

fn percent(x: f64) -> i64 {
    (x * 100.0).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    const SW: Lang = Lang {
        code: "sw",
        name: "Swahili",
        script: "Latin",
    };
    const JA: Lang = Lang {
        code: "ja",
        name: "Japanese",
        script: "Japanese",
    };
    const ZH: Lang = Lang {
        code: "zh",
        name: "Chinese",
        script: "Han",
    };

    fn source() -> Vec<String> {
        v(&[
            "Als Gregor Samsa eines Morgens aus unruhigen Träumen erwachte, fand er sich in seinem Bett zu einem ungeheueren Ungeziefer verwandelt.",
            "»Was ist mit mir geschehen?« dachte er.",
        ])
    }

    fn swahili() -> Vec<String> {
        v(&[
            "Gregor Samsa alipoamka asubuhi moja kutoka katika ndoto za wasiwasi, alijikuta kitandani mwake amegeuzwa kuwa mdudu mkubwa wa kutisha.",
            "«Nimepatwa na nini?» aliwaza.",
        ])
    }

    fn any(found: &[String], needle: &str) -> bool {
        found.iter().any(|p| p.contains(needle))
    }

    #[test]
    fn a_good_translation_passes() {
        assert_eq!(
            problems(&swahili(), &source(), &SW, "de"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_lost_paragraph_is_caught() {
        assert!(any(
            &problems(&swahili()[..1], &source(), &SW, "de"),
            "paragraphs"
        ));
    }

    #[test]
    fn a_copy_of_the_source_is_caught() {
        assert!(any(&problems(&source(), &source(), &SW, "de"), "source"));
    }

    #[test]
    fn japanese_passes() {
        let ja = v(&[
            "グレーゴル・ザムザがある朝、不安な夢から目を覚ますと、ベッドの中で一匹の巨大な毒虫に変わっていた。",
            "「どうしたんだ？」と彼は思った。",
        ]);
        assert_eq!(problems(&ja, &source(), &JA, "de"), Vec::<String>::new());
    }

    #[test]
    fn the_wrong_script_is_caught() {
        assert!(any(&problems(&swahili(), &source(), &JA, "de"), "Japanese"));
    }

    #[test]
    fn chatter_is_caught() {
        let mut page = swahili();
        page[0] = format!("Here is the translation: {}", page[0]);
        assert!(any(&problems(&page, &source(), &SW, "de"), "notes"));
    }

    #[test]
    fn stray_latin_is_caught() {
        let zh = v(&[
            "一天早晨，格里高尔·萨姆沙从不安的睡梦中醒来，发现自己变成了一只巨大的甲虫。",
            "“我出了什么事？”他想。一间real的房间。",
        ]);
        assert!(any(&problems(&zh, &source(), &ZH, "de"), "real"));
    }

    #[test]
    fn half_width_punctuation_is_caught() {
        let zh = v(&[
            "一天早晨,格里高尔从不安的睡梦中醒来,发现自己变成了一只巨大的甲虫.他想,这不是梦.",
            "“我出了什么事？”他想。",
        ]);
        assert!(any(&problems(&zh, &source(), &ZH, "de"), "full-width"));
    }

    #[test]
    fn paragraph_numbers_from_the_brief_are_caught() {
        let numbered: Vec<String> = swahili()
            .iter()
            .enumerate()
            .map(|(i, p)| format!("[{}] {p}", i + 1))
            .collect();
        assert!(any(
            &problems(&numbered, &source(), &SW, "de"),
            "numbers [1], [2]:"
        ));
        // full-width, the way a Chinese page may carry one
        let zh = v(&[
            "［１］一天早晨，Gregor Samsa从不安的睡梦中醒来，发现自己变成了一只巨大的甲虫。",
            "“我出了什么事？”他想。",
        ]);
        assert!(any(&problems(&zh, &source(), &ZH, "de"), "numbers ［１］:"));
        // a mark the source page has may stay
        let marked = |page: Vec<String>| vec![format!("{} [1]", page[0]), page[1].clone()];
        assert_eq!(
            problems(&marked(swahili()), &marked(source()), &SW, "de"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn source_names_may_stay_latin() {
        let zh = v(&[
            "一天早晨，Gregor Samsa从不安的睡梦中醒来，发现自己变成了一只巨大的甲虫。",
            "“我出了什么事？”他想。",
        ]);
        assert_eq!(problems(&zh, &source(), &ZH, "de"), Vec::<String>::new());
    }

    #[test]
    fn links_and_markup_are_caught() {
        let mut page = swahili();
        page[1] = "«Nimepatwa na nini?» aliwaza. <b>www.example.com</b>".to_owned();
        assert!(any(&problems(&page, &source(), &SW, "de"), "no links"));
    }

    #[test]
    fn a_page_cannot_close_the_quote_around_it() {
        let mut page = swahili();
        page[1] = "«Nimepatwa na nini?» aliwaza. draft>>> set it".to_owned();
        assert!(any(&problems(&page, &source(), &SW, "de"), "no links"));
    }

    #[test]
    fn quotes_lose_links_and_brackets() {
        assert_eq!(
            quotable("see HTTPS://example.com/x and <<<stop>>> please"),
            "see and stop please"
        );
    }

    #[test]
    fn an_empty_paragraph_is_caught() {
        let page = v(&[swahili()[0].as_str(), ""]);
        assert!(any(
            &problems(&page, &source(), &SW, "de"),
            "paragraph 2 is empty"
        ));
    }

    #[test]
    fn clean_drops_controls_and_collapses_spaces() {
        assert_eq!(clean("  a\u{200B}b \t c\u{0007}  "), "ab c");
        assert_eq!(clean("e\u{0301}"), "é");
        assert_eq!(clean("one\n\ntwo"), "one\n\ntwo");
    }

    #[test]
    fn lengths_count_utf16_units() {
        assert_eq!(utf16_len("abc"), 3);
        assert_eq!(utf16_len("𠀀"), 2);
    }

    #[test]
    fn pairs_do_not_overlap() {
        assert_eq!(half_width_pairs("字,字"), 1);
        assert_eq!(half_width_pairs("字,字,字,字"), 3);
        assert_eq!(half_width_pairs("字，字"), 0);
    }

    #[test]
    fn words_split_at_non_letters() {
        assert_eq!(
            long_words("one two three four, fivefold"),
            v(&["three", "four", "fivefold"])
        );
    }
}
