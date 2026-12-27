use std::ffi::{c_char, c_int, CString};
use std::path::PathBuf;

/// Kullanıcının karakter PNG klasörünü bulur (USAK_CHARACTERS_DIR, XDG veri
/// dizini, proje kökü `karakterler/`, çalışma dizini).
pub(super) fn discover_characters_dir() -> String {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(value) = std::env::var_os("USAK_CHARACTERS_DIR") {
        if !value.is_empty() {
            candidates.push(PathBuf::from(value));
        }
    }
    if let Some(value) = std::env::var_os("XDG_DATA_HOME") {
        candidates.push(PathBuf::from(value).join("usak").join("karakterler"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        candidates.push(home.join(".local/share/usak/karakterler"));
        candidates.push(home.join(".config/usak/karakterler"));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("karakterler"),
    );
    candidates.push(PathBuf::from("karakterler"));
    for candidate in candidates {
        if candidate.is_dir() {
            if let Ok(canonical) = candidate.canonicalize() {
                return canonical.to_string_lossy().into_owned();
            }
        }
    }
    String::new()
}

extern "C" {
    /// Karakter PNG'sinin saydam olmayan içerik sınır kutusunu kaynak piksel
    /// koordinatlarında döndürür (native/character_trim.cpp, Qt QImage).
    fn usak_image_trim_rect(
        path: *const c_char,
        x: *mut c_int,
        y: *mut c_int,
        width: *mut c_int,
        height: *mut c_int,
    ) -> c_int;
}

/// Karakter klasöründeki PNG'lerin kırpılmış içerik dikdörtgenlerini JSON
/// nesnesi olarak döndürür: `{"normal.png":{"x":47,"y":24,"w":640,"h":726}}`.
/// QML bu ölçülerle her karakteri eşit görsel yüksekliğe ölçekler; böylece
/// farklı piksel boyutu, en-boy oranı ve saydam boşluklar boyut zıplaması
/// oluşturmaz.
pub(super) fn character_trim_metrics(dir: &str) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return serde_json::Value::Object(map);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_png = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
        if !is_png {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Ok(c_path) = CString::new(path.to_string_lossy().as_bytes()) else {
            continue;
        };
        let (mut x, mut y, mut width, mut height) = (0, 0, 0, 0);
        // SAFETY: c_path NUL sonlandırmalı ve yaşam süresi çağrı boyunca yeterli;
        // çıkış işaretçileri geçerli ve ayrı değişkenlerdir.
        let ok = unsafe {
            usak_image_trim_rect(c_path.as_ptr(), &mut x, &mut y, &mut width, &mut height)
        };
        if ok != 0 && width > 0 && height > 0 {
            map.insert(
                name.to_string(),
                serde_json::json!({
                    "x": x,
                    "y": y,
                    "w": width,
                    "h": height,
                }),
            );
        }
    }
    serde_json::Value::Object(map)
}
