//! Masaüstü platform seçimi: widget arka ucunu QML'e bildirir.
//!
//! `layer-shell` yalnızca Wayland oturumunda ve layer-shell destekleyen
//! masaüstlerinde denenir; GNOME gibi layer-shell sunmayan kompozitörlerde
//! normal, çerçevesiz, her zaman üstte kalan pencereye düşülür.

use std::pin::Pin;

use cxx_qt_lib::QString;

fn widget_backend_from(
    platform_override: Option<&str>,
    wayland_display: Option<&str>,
    desktop: Option<&str>,
) -> &'static str {
    if let Some(forced) = platform_override.map(str::trim).filter(|v| !v.is_empty()) {
        return match forced.to_ascii_lowercase().as_str() {
            "layer-shell" | "layershell" => "layer-shell",
            _ => "fallback",
        };
    }

    let desktop = desktop.unwrap_or_default().to_ascii_uppercase();
    let disables_layer_shell = desktop.split(':').any(|part| {
        matches!(
            part.trim(),
            "GNOME" | "UBUNTU" | "UNITY" | "PANTHEON" | "KDE-PLASMA-X11"
        )
    });
    if disables_layer_shell {
        return "fallback";
    }

    let qt_platform = std::env::var("QT_QPA_PLATFORM").ok();
    let on_wayland = match qt_platform.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => value.to_ascii_lowercase().contains("wayland"),
        _ => wayland_display
            .map(str::trim)
            .is_some_and(|value| !value.is_empty()),
    };
    if on_wayland {
        "layer-shell"
    } else {
        "fallback"
    }
}

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type PlatformBridge = super::PlatformBridgeRust;

        /// Seçilen widget arka ucu: "layer-shell" veya "fallback".
        #[qinvokable]
        fn widget_backend(self: Pin<&mut PlatformBridge>) -> QString;
    }
}

#[derive(Default)]
pub struct PlatformBridgeRust;

impl ffi::PlatformBridge {
    pub fn widget_backend(self: Pin<&mut Self>) -> QString {
        let forced = std::env::var("USAK_WIDGET_BACKEND").ok();
        let wayland = std::env::var("WAYLAND_DISPLAY").ok();
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").ok();
        let backend =
            widget_backend_from(forced.as_deref(), wayland.as_deref(), desktop.as_deref());
        tracing::info!(backend, "widget arka ucu seçildi");
        QString::from(backend)
    }
}

#[cfg(test)]
mod tests {
    use super::widget_backend_from;

    #[test]
    fn wayland_kde_hyprland_use_layer_shell() {
        assert_eq!(
            widget_backend_from(None, Some("wayland-0"), Some("KDE")),
            "layer-shell"
        );
        assert_eq!(
            widget_backend_from(None, Some("wayland-1"), Some("Hyprland")),
            "layer-shell"
        );
        assert_eq!(
            widget_backend_from(None, Some("wayland-1"), Some("sway")),
            "layer-shell"
        );
    }

    #[test]
    fn gnome_and_x11_fall_back_to_normal_window() {
        assert_eq!(
            widget_backend_from(None, Some("wayland-0"), Some("GNOME")),
            "fallback"
        );
        assert_eq!(
            widget_backend_from(None, Some("wayland-0"), Some("ubuntu:GNOME")),
            "fallback"
        );
        assert_eq!(widget_backend_from(None, None, Some("KDE")), "fallback");
        assert_eq!(widget_backend_from(None, None, Some("XFCE")), "fallback");
    }

    #[test]
    fn user_override_can_force_either_backend() {
        assert_eq!(
            widget_backend_from(Some("fallback"), Some("wayland-0"), Some("KDE")),
            "fallback"
        );
        assert_eq!(
            widget_backend_from(Some("layer-shell"), None, Some("GNOME")),
            "layer-shell"
        );
    }
}
