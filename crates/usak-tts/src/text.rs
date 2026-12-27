//! Ajan yanıtından seslendirilecek cümleleri çıkarır.
//!
//! Orijinal mesaj metni UI ve veritabanında değişmeden kalır; burada yalnızca
//! TTS için konuşulabilir temsil üretilir. Kod blokları, tablo/terminal içeriği
//! ve markdown işaretleri seslendirilmez; yarım cümleler tamamlanmadan TTS'e
//! verilmez.

#[derive(Debug, Default)]
pub struct SpeechFilter {
    accumulated: String,
    emitted_count: usize,
}

impl SpeechFilter {
    pub fn push_delta(&mut self, delta: &str) -> Vec<String> {
        if delta.is_empty() {
            return Vec::new();
        }
        self.accumulated.push_str(delta);
        let sentences = extract_sentences(&self.accumulated, false);
        self.take_new(sentences)
    }

    /// Ajan mesajı tamamlandığında kalan son cümleyi/cümleleri döndürür.
    pub fn finish(&mut self) -> Vec<String> {
        let sentences = extract_sentences(&self.accumulated, true);
        self.take_new(sentences)
    }

    fn take_new(&mut self, sentences: Vec<String>) -> Vec<String> {
        if sentences.len() <= self.emitted_count {
            return Vec::new();
        }
        let new_items = sentences[self.emitted_count..].to_vec();
        self.emitted_count = sentences.len();
        new_items
    }
}

/// Metni TTS için markdown'sız konuşma metnine çevirip cümlelere ayırır.
pub fn extract_sentences(text: &str, flush: bool) -> Vec<String> {
    let mut in_fence = false;
    let mut spoken = String::new();
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        // Tablo ayırıcı satırları ve yalnızca sembolden oluşan satırları atla.
        if trimmed.starts_with('|') && trimmed.chars().all(|c| "|-: ".contains(c)) {
            continue;
        }
        let cleaned = clean_markdown_line(trimmed);
        if cleaned.is_empty() {
            continue;
        }
        if !spoken.is_empty() && !spoken.ends_with(' ') {
            spoken.push(' ');
        }
        spoken.push_str(&cleaned);
        spoken.push(' ');
    }
    split_sentences(&spoken, flush)
}

fn clean_markdown_line(line: &str) -> String {
    let mut line = line.trim().to_string();
    if line.is_empty() {
        return line;
    }
    // Başlık ve liste işaretleri
    while let Some(rest) = line.strip_prefix('#') {
        line = rest.trim_start().to_string();
    }
    for marker in ["- ", "* ", "+ ", "• "] {
        if let Some(rest) = line.strip_prefix(marker) {
            line = rest.to_string();
            break;
        }
    }
    // Bağlantı: [metin](adres) -> metin
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '[' {
            let mut label = String::new();
            while let Some(&next) = chars.peek() {
                if next == ']' {
                    chars.next();
                    break;
                }
                label.push(next);
                chars.next();
            }
            if chars.peek() == Some(&'(') {
                chars.next();
                let mut depth = 1usize;
                for next in chars.by_ref() {
                    if next == '(' {
                        depth += 1;
                    } else if next == ')' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
                out.push_str(&label);
            } else {
                out.push('[');
                out.push_str(&label);
                out.push(']');
            }
        } else {
            out.push(ch);
        }
    }
    // Inline kod ve vurgu işaretlerini kaldır (içerik korunur).
    let filtered: String = out
        .chars()
        .filter(|ch| !matches!(ch, '`' | '*' | '_' | '~'))
        .collect();
    // Satır içi kod noktalarını ve fazla boşlukları sadeleştir.
    filtered.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn split_sentences(text: &str, flush: bool) -> Vec<String> {
    let mut sentences = Vec::new();
    let chars: Vec<char> = text.trim().chars().collect();
    let mut start = 0usize;
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        let is_terminator = matches!(ch, '.' | '!' | '?' | '…');
        if is_terminator {
            let next = chars.get(index + 1).copied();
            let boundary = match next {
                None => true,
                Some(next) => next.is_whitespace(),
            };
            if boundary {
                let mut end = index + 1;
                while end < chars.len() && matches!(chars[end], '.' | '!' | '?') {
                    end += 1;
                }
                let sentence: String = chars[start..end].iter().collect();
                let sentence = normalize_for_speech(sentence.trim());
                if !sentence.is_empty() {
                    sentences.push(sentence);
                }
                index = end;
                // Devam eden boşlukları atla
                while index < chars.len() && chars[index].is_whitespace() {
                    index += 1;
                }
                start = index;
                continue;
            }
        }
        index += 1;
    }
    if flush && start < chars.len() {
        let rest: String = chars[start..].iter().collect();
        let rest = normalize_for_speech(rest.trim());
        if !rest.is_empty() {
            sentences.push(rest);
        }
    }
    sentences
}

/// TTS için konuşma dostu Türkçe normalizasyon.
///
/// Sayıları, yüzdeleri, para birimlerini, saatleri, kısaltmaları, birimleri
/// ve URL/e-posta adreslerini konuşulabilir hale getirir. Kod/identifier ve
/// dosya adlarına (`LoginController.php`, `v2.6.7`) dokunmaz.
pub fn normalize_for_speech(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !word.is_empty() {
                out.push_str(&normalize_word(&word));
                word.clear();
            }
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            word.push(ch);
        }
    }
    if !word.is_empty() {
        out.push_str(&normalize_word(&word));
    }
    out.trim().to_string()
}

fn is_core_symbol(ch: char) -> bool {
    matches!(ch, '%' | '‰' | '₺' | '$' | '€' | '£')
}

fn is_core_edge(ch: char) -> bool {
    ch.is_alphanumeric() || is_core_symbol(ch)
}

/// Kelimenin başındaki/sonundaki noktalama işaretlerini koruyup çekirdeği
/// (`2026`, `%50`, `14:30`, `Dr`, `TL`) ayırır.
fn split_token(word: &str) -> Option<(&str, &str, &str)> {
    let mut start = None;
    let mut end = None;
    for (index, ch) in word.char_indices() {
        if is_core_edge(ch) {
            if start.is_none() {
                start = Some(index);
            }
            end = Some(index + ch.len_utf8());
        }
    }
    let (start, end) = (start?, end?);
    Some((&word[..start], &word[start..end], &word[end..]))
}

fn normalize_word(word: &str) -> String {
    let Some((prefix, core, suffix)) = split_token(word) else {
        return word.to_string();
    };
    format!("{prefix}{}{suffix}", normalize_core(core))
}

fn normalize_core(core: &str) -> String {
    if let Some(mapped) = abbreviation(core) {
        return mapped.to_string();
    }
    let lower = core.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("www.") {
        return "bağlantı".to_string();
    }
    if looks_like_email(core) {
        return "e-posta adresi".to_string();
    }
    if let Some(text) = normalize_percent(core) {
        return text;
    }
    if let Some(text) = normalize_currency(core) {
        return text;
    }
    if let Some(text) = normalize_time(core) {
        return text;
    }
    if let Some(text) = normalize_number(core) {
        return text;
    }
    core.to_string()
}

fn abbreviation(core: &str) -> Option<&'static str> {
    match core {
        "TL" | "tl" => Some("Türk lirası"),
        "USD" => Some("dolar"),
        "EUR" => Some("avro"),
        "GBP" => Some("sterlin"),
        "Dr" => Some("Doktor"),
        "Prof" => Some("Profesör"),
        "Sn" => Some("Sayın"),
        "No" => Some("numara"),
        "vb" => Some("ve benzeri"),
        "vs" => Some("vesaire"),
        "örn" => Some("örneğin"),
        "bkz" => Some("bakınız"),
        "yy" => Some("yüzyıl"),
        "km" => Some("kilometre"),
        "kg" => Some("kilogram"),
        "mg" => Some("miligram"),
        "cm" => Some("santimetre"),
        "mm" => Some("milimetre"),
        "MB" => Some("megabayt"),
        "GB" => Some("gigabayt"),
        "TB" => Some("terabayt"),
        "KB" => Some("kilobayt"),
        "ms" => Some("milisaniye"),
        "sn" => Some("saniye"),
        "dk" => Some("dakika"),
        "Hz" => Some("hertz"),
        "kHz" => Some("kilohertz"),
        "MHz" => Some("megahertz"),
        "GHz" => Some("gigahertz"),
        "°C" => Some("derece santigrat"),
        _ => None,
    }
}

fn looks_like_email(core: &str) -> bool {
    let Some((local, domain)) = core.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && core.matches('@').count() == 1
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

fn normalize_percent(core: &str) -> Option<String> {
    let (word, rest) = core
        .strip_prefix('%')
        .map(|rest| ("yüzde", rest))
        .or_else(|| core.strip_suffix('%').map(|rest| ("yüzde", rest)))
        .or_else(|| core.strip_prefix('‰').map(|rest| ("binde", rest)))
        .or_else(|| core.strip_suffix('‰').map(|rest| ("binde", rest)))?;
    Some(format!("{word} {}", normalize_number(rest)?))
}

fn normalize_currency(core: &str) -> Option<String> {
    let mut chars = core.chars();
    let symbol = chars.next()?;
    let name = match symbol {
        '₺' => "Türk lirası",
        '$' => "dolar",
        '€' => "avro",
        '£' => "sterlin",
        _ => return None,
    };
    let rest = chars.as_str();
    Some(format!("{} {name}", normalize_number(rest)?))
}

fn normalize_time(core: &str) -> Option<String> {
    let (hour_text, minute_text) = core.split_once(':')?;
    if hour_text.is_empty()
        || hour_text.len() > 2
        || minute_text.len() != 2
        || !hour_text.chars().all(|ch| ch.is_ascii_digit())
        || !minute_text.chars().all(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    let hour: u64 = hour_text.parse().ok()?;
    let minute: u64 = minute_text.parse().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }
    let hour_words = number_to_turkish(hour)?;
    if minute == 0 {
        Some(hour_words)
    } else if minute < 10 {
        Some(format!("{hour_words} sıfır {}", number_to_turkish(minute)?))
    } else {
        Some(format!("{hour_words} {}", number_to_turkish(minute)?))
    }
}

fn normalize_number(core: &str) -> Option<String> {
    if core.is_empty() {
        return None;
    }
    if core.chars().all(|ch| ch.is_ascii_digit()) {
        return Some(read_integer(core));
    }
    if let Some((integer, fraction)) = core.split_once(',') {
        if !integer.is_empty()
            && !fraction.is_empty()
            && !fraction.contains(',')
            && integer.chars().all(|ch| ch.is_ascii_digit())
            && fraction.chars().all(|ch| ch.is_ascii_digit())
        {
            return Some(format!(
                "{} virgül {}",
                read_integer(integer),
                read_fraction(fraction)
            ));
        }
    }
    if core.contains('.') {
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() >= 2
            && (1..=3).contains(&parts[0].len())
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.chars().all(|ch| ch.is_ascii_digit()))
            && parts[1..].iter().all(|part| part.len() == 3)
        {
            let joined: String = parts.concat();
            return Some(read_integer(&joined));
        }
    }
    None
}

fn read_integer(digits: &str) -> String {
    if digits.len() > 1 && digits.starts_with('0') {
        return read_digits(digits);
    }
    digits
        .parse::<u64>()
        .ok()
        .and_then(number_to_turkish)
        .unwrap_or_else(|| read_digits(digits))
}

fn read_fraction(digits: &str) -> String {
    if digits.starts_with('0') {
        return read_digits(digits);
    }
    digits
        .parse::<u64>()
        .ok()
        .and_then(number_to_turkish)
        .unwrap_or_else(|| read_digits(digits))
}

const DIGIT_WORDS: [&str; 10] = [
    "sıfır", "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz",
];
const TENS_WORDS: [&str; 10] = [
    "", "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan",
];
const SCALE_WORDS: [&str; 5] = ["", "bin", "milyon", "milyar", "trilyon"];

fn read_digits(digits: &str) -> String {
    digits
        .chars()
        .filter_map(|ch| ch.to_digit(10).map(|d| DIGIT_WORDS[d as usize]))
        .collect::<Vec<_>>()
        .join(" ")
}

/// 0..=999_999_999_999_999 aralığındaki sayıyı Türkçe okunuşuna çevirir.
pub fn number_to_turkish(number: u64) -> Option<String> {
    if number >= 1_000_000_000_000_000 {
        return None;
    }
    if number == 0 {
        return Some("sıfır".to_string());
    }
    let mut groups = Vec::new();
    let mut remaining = number;
    while remaining > 0 {
        groups.push((remaining % 1000) as u16);
        remaining /= 1000;
    }
    let mut parts = Vec::new();
    for (index, group) in groups.iter().enumerate().rev() {
        if *group == 0 {
            continue;
        }
        let scale = SCALE_WORDS[index];
        // 1000 "bin" okunur, 2000 "iki bin"; 1.000.000 ise "bir milyon".
        if index == 1 && *group == 1 {
            parts.push("bin".to_string());
            continue;
        }
        let words = three_digits_to_turkish(*group);
        if scale.is_empty() {
            parts.push(words);
        } else {
            parts.push(format!("{words} {scale}"));
        }
    }
    Some(parts.join(" "))
}

fn three_digits_to_turkish(number: u16) -> String {
    let mut parts = Vec::new();
    let hundreds = number / 100;
    let tens = (number % 100) / 10;
    let ones = number % 10;
    if hundreds > 0 {
        if hundreds == 1 {
            parts.push("yüz".to_string());
        } else {
            parts.push(format!("{} yüz", DIGIT_WORDS[hundreds as usize]));
        }
    }
    if tens > 0 {
        parts.push(TENS_WORDS[tens as usize].to_string());
    }
    if ones > 0 {
        parts.push(DIGIT_WORDS[ones as usize].to_string());
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_sentence_is_not_emitted_before_finish() {
        let mut filter = SpeechFilter::default();
        assert!(filter.push_delta("Sorunu bulduk").is_empty());
        assert!(filter.push_delta(", şimdi ").is_empty());
        let first = filter.push_delta("düzeltiyorum.");
        assert_eq!(first, vec!["Sorunu bulduk, şimdi düzeltiyorum."]);
        assert!(filter.finish().is_empty());
    }

    #[test]
    fn markdown_and_code_blocks_are_not_spoken_but_text_is_preserved_for_ui() {
        let markdown = "Sorunu buldum.\n\n```rust\nlet secret = 42;\n```\n\n`LoginController` dosyasında **null** kontrolü eksik.\n\nŞimdi testi çalıştırıyorum.";
        let sentences = extract_sentences(markdown, true);
        assert_eq!(
            sentences,
            vec![
                "Sorunu buldum.".to_string(),
                "LoginController dosyasında null kontrolü eksik.".to_string(),
                "Şimdi testi çalıştırıyorum.".to_string(),
            ]
        );
        assert!(!sentences.join(" ").contains("secret"));
        assert!(!sentences.join(" ").contains("```"));
    }

    #[test]
    fn streaming_filter_dedups_sentences_across_deltas() {
        let mut filter = SpeechFilter::default();
        let mut spoken = Vec::new();
        for delta in ["Birinci cümle. ", "İkinci cüm", "le tamamlandı! Kalan"] {
            spoken.extend(filter.push_delta(delta));
        }
        assert_eq!(spoken, vec!["Birinci cümle.", "İkinci cümle tamamlandı!"]);
        let tail = filter.finish();
        assert_eq!(tail, vec!["Kalan"]);
        assert!(filter.finish().is_empty());
    }

    #[test]
    fn filename_with_dot_is_not_split() {
        let sentences = extract_sentences("LoginController.php dosyasını aç.", true);
        assert_eq!(sentences, vec!["LoginController.php dosyasını aç."]);
    }

    #[test]
    fn turkish_numbers_are_spoken_naturally() {
        assert_eq!(number_to_turkish(0).as_deref(), Some("sıfır"));
        assert_eq!(number_to_turkish(5).as_deref(), Some("beş"));
        assert_eq!(number_to_turkish(10).as_deref(), Some("on"));
        assert_eq!(number_to_turkish(100).as_deref(), Some("yüz"));
        assert_eq!(number_to_turkish(1000).as_deref(), Some("bin"));
        assert_eq!(
            number_to_turkish(2026).as_deref(),
            Some("iki bin yirmi altı")
        );
        assert_eq!(
            number_to_turkish(1_000_001).as_deref(),
            Some("bir milyon bir")
        );
        assert_eq!(number_to_turkish(2_000_000).as_deref(), Some("iki milyon"));
        assert_eq!(number_to_turkish(1_000_000_000_000_000), None);
    }

    #[test]
    fn speech_normalization_handles_numbers_percent_currency_time_and_abbreviations() {
        assert_eq!(
            normalize_for_speech("2026 yılında %50 tamamlandı."),
            "iki bin yirmi altı yılında yüzde elli tamamlandı."
        );
        assert_eq!(
            normalize_for_speech("3,5 saat sonra 250 TL öde."),
            "üç virgül beş saat sonra iki yüz elli Türk lirası öde."
        );
        assert_eq!(
            normalize_for_speech("Toplantı 14:30."),
            "Toplantı on dört otuz."
        );
        assert_eq!(
            normalize_for_speech("Toplantı 09:05."),
            "Toplantı dokuz sıfır beş."
        );
        assert_eq!(
            normalize_for_speech("Dr. Ayşe 3 kg elma aldı."),
            "Doktor. Ayşe üç kilogram elma aldı."
        );
        assert_eq!(
            normalize_for_speech("₺1.250 ödedim."),
            "bin iki yüz elli Türk lirası ödedim."
        );
        assert_eq!(
            normalize_for_speech("Ürün %25 indirimli."),
            "Ürün yüzde yirmi beş indirimli."
        );
        assert_eq!(
            normalize_for_speech("Sipariş numarası 007."),
            "Sipariş numarası sıfır sıfır yedi."
        );
    }

    #[test]
    fn speech_normalization_handles_urls_emails_and_preserves_code_identifiers() {
        assert_eq!(
            normalize_for_speech("https://example.com adresine bak."),
            "bağlantı adresine bak."
        );
        assert_eq!(
            normalize_for_speech("Bana destek@example.com yaz."),
            "Bana e-posta adresi yaz."
        );
        assert_eq!(
            normalize_for_speech("LoginController.php dosyasını v2.6.7 sürümüyle aç."),
            "LoginController.php dosyasını v2.6.7 sürümüyle aç."
        );
    }
}
