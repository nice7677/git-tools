//! Text of files that are not UTF-8. Only encodings that are certain count: a guess would damage the file when it is saved.

use encoding_rs::EUC_KR;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    /// with everything CP949 adds to it
    EucKr,
}

pub const BOM: &[u8] = b"\xef\xbb\xbf";

impl Encoding {
    pub fn name(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::EucKr => "EUC-KR",
        }
    }

    /// By a name as in `.gitattributes`.
    pub fn by_name(name: &str) -> Option<Self> {
        match encoding_rs::Encoding::for_label(name.trim().as_bytes()) {
            Some(e) if e == encoding_rs::UTF_8 => Some(Encoding::Utf8),
            Some(e) if e == EUC_KR => Some(Encoding::EucKr),
            // iconv's names for it
            _ if ["cp949", "uhc", "ms949"].iter().any(|n| n.eq_ignore_ascii_case(name.trim())) => Some(Encoding::EucKr),
            _ => None,
        }
    }

    /// `None` unless `encode` gives the same bytes again.
    pub fn decode(self, bytes: &[u8]) -> Option<String> {
        match self {
            Encoding::Utf8 => String::from_utf8(bytes.to_vec()).ok(),
            Encoding::EucKr => {
                let text = EUC_KR.decode_without_bom_handling_and_without_replacement(bytes)?.into_owned();
                self.encode(&text).is_ok_and(|b| b == bytes).then_some(text)
            }
        }
    }

    /// `Err`: the first character it does not have.
    pub fn encode(self, text: &str) -> Result<Vec<u8>, char> {
        match self {
            Encoding::Utf8 => Ok(text.as_bytes().to_vec()),
            Encoding::EucKr => {
                let (bytes, _, failed) = EUC_KR.encode(text);
                if !failed {
                    return Ok(bytes.into_owned());
                }
                let mut buf = [0u8; 4];
                Err(text.chars().find(|c| EUC_KR.encode(c.encode_utf8(&mut buf)).2).unwrap_or('\u{fffd}'))
            }
        }
    }
}

/// The one encoding that all of `texts` (versions of one file) are certainly in.
pub fn certain(texts: &[&[u8]]) -> Option<Encoding> {
    if texts.iter().any(|t| t.contains(&0)) {
        return None;
    }
    if texts.iter().all(|t| std::str::from_utf8(t).is_ok()) {
        return Some(Encoding::Utf8);
    }
    // the same letters in UTF-8 on one side would be damaged by the other
    let one_kind = texts.iter().all(|t| t.is_ascii() || std::str::from_utf8(t).is_err());
    (one_kind && texts.iter().all(|t| Encoding::EucKr.decode(t).is_some()) && looks_korean(texts)).then_some(Encoding::EucKr)
}

/// Japanese, Chinese and Western texts are often valid EUC-KR as well, but turn into Hanja, single jamo and rare syllables
/// there. Korean consists of the 2350 usual syllables, almost without exception.
fn looks_korean(texts: &[&[u8]]) -> bool {
    let (mut usual, mut other) = (0usize, 0usize);
    for t in texts {
        let mut i = 0;
        while i < t.len() {
            if t[i] < 0x80 {
                i += 1;
                continue;
            }
            match (t[i], t.get(i + 1).copied().unwrap_or(0)) {
                (0xb0..=0xc8, 0xa1..=0xfe) => usual += 1,
                // punctuation, wide letters, lines of tables: in all of them alike
                (0xa1..=0xa3 | 0xa6, 0xa1..=0xfe) => {}
                _ => other += 1,
            }
            i += 2;
        }
    }
    usual >= 2 && other * 9 <= usual
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn korean_is_told_from_its_neighbours() {
        let kr = |s: &str| Encoding::EucKr.encode(s).unwrap();
        for s in ["// 이 함수는 값을 돌려준다 → “확인”", "// ───── 설정 ─────\nx = 1", "한글"] {
            assert_eq!(certain(&[&kr(s)]), Some(Encoding::EucKr), "{s}");
        }
        assert_eq!(certain(&[&kr("한글 주석"), b"plain"]), Some(Encoding::EucKr));
        for (enc, s) in [
            (encoding_rs::SHIFT_JIS, "この関数は値を返します。設定ファイルを読み込む"),
            (encoding_rs::EUC_JP, "この関数は値を返します。設定ファイルを読み込む"),
            (encoding_rs::EUC_JP, "設定値確認処理"),
            (encoding_rs::GBK, "这个函数返回一个值，读取配置文件并检查结果"),
            (encoding_rs::GBK, "获取用户信息"),
            (encoding_rs::BIG5, "這個函數返回一個值，讀取設定檔"),
            (encoding_rs::WINDOWS_1252, "größer, über, café, ÄÖÜ, señor"),
            (encoding_rs::WINDOWS_1251, "Эта функция возвращает значение"),
        ] {
            let b = enc.encode(s).0.into_owned();
            assert_eq!(certain(&[&b]), None, "{} {s}", enc.name());
        }
    }

    #[test]
    fn names() {
        assert_eq!(["utf-8", "UTF8", "euc-kr", "CP949", "UHC", "ks_c_5601-1987"].map(|n| Encoding::by_name(n).map(Encoding::name)), ["UTF-8", "UTF-8", "EUC-KR", "EUC-KR", "EUC-KR", "EUC-KR"].map(Some));
        assert_eq!(Encoding::by_name("shift_jis"), None);
    }
}
