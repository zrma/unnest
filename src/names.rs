use anyhow::{Result, bail, ensure};
use chardetng::{EncodingDetector, Iso2022JpDetection, Utf8Detection};
use encoding_rs::{BIG5, EUC_KR, Encoding, GBK, SHIFT_JIS, UTF_8};
use unicode_normalization::UnicodeNormalization;

pub type Codec = &'static Encoding;
pub type Selection = Option<Codec>;
const LEGACY: [Codec; 4] = [EUC_KR, SHIFT_JIS, GBK, BIG5];

pub fn parse(s: &str) -> Result<Option<Codec>, String> {
    match s.to_ascii_lowercase().replace(['-', '_'], "").as_str() {
        "auto" => Ok(None),
        "utf8" => Ok(Some(UTF_8)),
        "cp949" | "euckr" | "949" => Ok(Some(EUC_KR)),
        "cp932" | "shiftjis" | "sjis" | "932" => Ok(Some(SHIFT_JIS)),
        "cp936" | "gbk" | "936" => Ok(Some(GBK)),
        "cp950" | "big5" | "950" => Ok(Some(BIG5)),
        _ => Err("auto, utf-8, cp949, cp932, gbk, big5 중 하나를 지정하세요".into()),
    }
}

pub fn label(c: Codec) -> &'static str {
    if c == EUC_KR {
        "CP949"
    } else if c == SHIFT_JIS {
        "CP932"
    } else {
        c.name()
    }
}

pub fn decode(c: Codec, raw: &[u8]) -> Result<String> {
    let Some(s) = c.decode_without_bom_handling_and_without_replacement(raw) else {
        bail!("{}로 파일명을 읽을 수 없습니다", label(c))
    };
    Ok(s.nfc().collect())
}

// UTF-8 표기가 없는 항목에만 하나의 레거시 인코딩을 적용한다.
pub fn detect(raw: &[&[u8]], force: Option<Codec>) -> Result<Codec> {
    if let Some(c) = force {
        return Ok(c);
    }
    if raw.iter().all(|s| std::str::from_utf8(s).is_ok()) {
        return Ok(UTF_8);
    }
    let valid: Vec<_> = LEGACY
        .into_iter()
        .filter(|c| raw.iter().all(|b| decode(c, b).is_ok()))
        .collect();
    if valid.len() == 1 {
        return Ok(valid[0]);
    }
    let mut detector = EncodingDetector::new(Iso2022JpDetection::Deny);
    let mut evidence = std::collections::HashSet::new();
    for bytes in raw {
        for part in bytes.split(|b| *b == b'/') {
            if !part.is_ascii() && evidence.insert(part) {
                detector.feed(part, false);
                detector.feed(b" ", false);
            }
        }
    }
    detector.feed(b"", true);
    // UTF-8은 앞서 확인했다. 중복을 뺀 근거가 충분하고 모든 이름을 읽을 수 있는 후보만 채택한다.
    let guess = detector.guess(None, Utf8Detection::Deny);
    let count = evidence
        .iter()
        .flat_map(|s| s.iter())
        .filter(|b| !b.is_ascii())
        .count();
    if count >= 12 && valid.contains(&guess) {
        return Ok(guess);
    }
    for c in valid {
        if let Some(sample) = raw.iter().find(|s| std::str::from_utf8(s).is_err()) {
            eprintln!(
                "  --encoding {}  {:?}",
                label(c),
                decode(c, sample)?.chars().take(140).collect::<String>()
            );
        }
    }
    bail!(
        "파일명 인코딩이 모호하거나 섞여 있습니다. 압축 파일 하나를 지정해 --encoding 옵션으로 확인하세요"
    )
}

pub fn key(name: &str) -> String {
    name.trim().nfc().flat_map(char::to_lowercase).collect()
}

pub fn parts(name: &str) -> Result<Vec<String>> {
    let n = name.replace('\\', "/");
    let n = n.strip_suffix('/').unwrap_or(&n);
    ensure!(!n.is_empty() && n.len() <= 4096, "비어 있거나 너무 긴 경로");
    let mut out = Vec::new();
    for part in n.split('/') {
        ensure!(
            out.len() < 64
                && !matches!(part, "" | "." | "..")
                && part.len() <= 255
                && !part.contains(':')
                && !part.chars().any(char::is_control),
            "허용되지 않는 경로 {name:?}"
        );
        out.push(part.to_owned());
    }
    Ok(out)
}

pub fn ignored(parts: &[String]) -> bool {
    parts.iter().any(|p| {
        p.eq_ignore_ascii_case("__MACOSX")
            || p.eq_ignore_ascii_case(".DS_Store")
            || p.eq_ignore_ascii_case("Thumbs.db")
            || p.starts_with("._")
    })
}
