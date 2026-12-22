//! Complex-script (Indic/Bengali) & RTL (Arabic/Hebrew) layout helpers (`Q175`).
//!
//! Ensures confirm dialogs, status badges, and labels pick the right text direction
//! and font fallback chain without corrupting conjuncts or BiDi ordering.

use serde::{Deserialize, Serialize};

/// Base text layout direction for UI widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextDirection {
    Ltr,
    Rtl,
}

/// Detected Unicode script category for font fallback selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptProfile {
    Latin,
    Bengali,
    Arabic,
    Hebrew,
    Devanagari,
    Mixed,
}

/// Returns `true` if `ch` belongs to the Bengali Unicode block.
const fn is_bengali(ch: char) -> bool {
    matches!(ch, '\u{0980}'..='\u{09FF}')
}

/// Returns `true` if `ch` belongs to Arabic or Arabic Presentation Forms.
const fn is_arabic(ch: char) -> bool {
    matches!(
        ch,
        '\u{0600}'..='\u{06FF}'
            | '\u{0750}'..='\u{077F}'
            | '\u{08A0}'..='\u{08FF}'
            | '\u{FB50}'..='\u{FDFF}'
            | '\u{FE70}'..='\u{FEFF}'
    )
}

/// Returns `true` if `ch` belongs to the Hebrew Unicode block.
const fn is_hebrew(ch: char) -> bool {
    matches!(ch, '\u{0590}'..='\u{05FF}')
}

/// Returns `true` if `ch` belongs to the Devanagari Unicode block.
const fn is_devanagari(ch: char) -> bool {
    matches!(ch, '\u{0900}'..='\u{097F}')
}

/// Classifies the script composition of `text`.
pub fn detect_script_profile(text: &str) -> ScriptProfile {
    let mut has_latin = false;
    let mut has_bn = false;
    let mut has_ar = false;
    let mut has_hebrew = false;
    let mut has_devanagari = false;

    for ch in text.chars() {
        if is_bengali(ch) {
            has_bn = true;
        } else if is_arabic(ch) {
            has_ar = true;
        } else if is_hebrew(ch) {
            has_hebrew = true;
        } else if is_devanagari(ch) {
            has_devanagari = true;
        } else if ch.is_ascii_alphabetic() {
            has_latin = true;
        }
    }

    let count = u8::from(has_latin)
        + u8::from(has_bn)
        + u8::from(has_ar)
        + u8::from(has_hebrew)
        + u8::from(has_devanagari);

    if count > 1 {
        ScriptProfile::Mixed
    } else if has_bn {
        ScriptProfile::Bengali
    } else if has_ar {
        ScriptProfile::Arabic
    } else if has_hebrew {
        ScriptProfile::Hebrew
    } else if has_devanagari {
        ScriptProfile::Devanagari
    } else {
        ScriptProfile::Latin
    }
}

/// Detects the base paragraph direction (`Rtl` if strong RTL letters appear first
/// or dominate, otherwise `Ltr`).
pub fn detect_direction(text: &str) -> TextDirection {
    let mut rtl = 0usize;
    let mut ltr = 0usize;
    for ch in text.chars() {
        if is_arabic(ch) || is_hebrew(ch) {
            rtl += 1;
        } else if is_bengali(ch) || is_devanagari(ch) || ch.is_ascii_alphabetic() {
            ltr += 1;
        }
    }
    if rtl > ltr {
        TextDirection::Rtl
    } else {
        TextDirection::Ltr
    }
}

/// Ordered cross-OS font fallback suggestions for complex scripts.
pub const fn recommended_font_fallbacks(profile: ScriptProfile) -> &'static [&'static str] {
    match profile {
        ScriptProfile::Bengali => &["Noto Sans Bengali", "Nirmala UI", "Kohinoor Bangla"],
        ScriptProfile::Arabic => &["Noto Sans Arabic", "Segoe UI", "SF Arabic"],
        ScriptProfile::Hebrew => &["Noto Sans Hebrew", "Segoe UI", "Arial Hebrew"],
        ScriptProfile::Devanagari => &["Noto Sans Devanagari", "Nirmala UI", "Kohinoor Devanagari"],
        ScriptProfile::Mixed => &[
            "Noto Sans",
            "Noto Sans Bengali",
            "Noto Sans Arabic",
            "Noto Sans Devanagari",
        ],
        ScriptProfile::Latin => &["Inter", "Segoe UI", "SF Pro Text", "Noto Sans"],
    }
}

/// Structured label descriptor ready for `iced` / native rendering (`Q175`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShapedLabelSpec {
    pub text: String,
    pub script: ScriptProfile,
    pub direction: TextDirection,
    pub primary_font_hint: String,
}

impl ShapedLabelSpec {
    /// Builds a layout descriptor by detecting script profile, direction, and font hint.
    pub fn from_text(text: impl Into<String>) -> Self {
        let owned = text.into();
        let script = detect_script_profile(&owned);
        let direction = detect_direction(&owned);
        let primary_font_hint = recommended_font_fallbacks(script)
            .first()
            .copied()
            .unwrap_or("Noto Sans")
            .to_owned();
        Self {
            text: owned,
            script,
            direction,
            primary_font_hint,
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn detects_bengali_arabic_hebrew_and_mixed_scripts() {
        let bn = ShapedLabelSpec::from_text("স্বাগতম প্রশ্ন মুছুন");
        assert_eq!(bn.script, ScriptProfile::Bengali);
        assert_eq!(bn.direction, TextDirection::Ltr);
        assert_eq!(bn.primary_font_hint, "Noto Sans Bengali");

        let ar = ShapedLabelSpec::from_text("تأكيد حذف الحساب");
        assert_eq!(ar.script, ScriptProfile::Arabic);
        assert_eq!(ar.direction, TextDirection::Rtl);
        assert_eq!(ar.primary_font_hint, "Noto Sans Arabic");

        let he = ShapedLabelSpec::from_text("מחיקת חשבון");
        assert_eq!(he.script, ScriptProfile::Hebrew);
        assert_eq!(he.direction, TextDirection::Rtl);

        let mixed = ShapedLabelSpec::from_text("ড্রাইভার আপডেট (v2.0.2)");
        assert_eq!(mixed.script, ScriptProfile::Mixed);
        assert_eq!(mixed.direction, TextDirection::Ltr);
    }
}
