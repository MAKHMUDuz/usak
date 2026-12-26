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
                let sentence = sentence.trim().to_string();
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
        let rest = rest.trim().to_string();
        if !rest.is_empty() {
            sentences.push(rest);
        }
    }
    sentences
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
}
