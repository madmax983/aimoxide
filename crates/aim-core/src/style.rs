//! How a whole message looks.

use std::fmt;

use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

/// The formatting of a message.  Every field is optional on input and present
/// on output; unknown fields and values are refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Style {
    /// Bold text.
    pub bold: bool,
    /// Italic text.
    pub italic: bool,
    /// Underlined text.
    pub underline: bool,
    /// The text colour; `None` is the reader's default.
    pub color: Option<Color>,
    /// The colour behind the text; `None` is the reader's default.
    pub background: Option<Color>,
    /// The size.
    pub size: FontSize,
    /// The font; `None` is the reader's default.
    pub font: Option<Font>,
}

/// A colour, written `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    /// Red.
    pub red: u8,
    /// Green.
    pub green: u8,
    /// Blue.
    pub blue: u8,
}

impl Color {
    /// Reads `#rrggbb`, in either case.
    pub fn parse(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        // from_str_radix would also take a sign.
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let rgb = u32::from_str_radix(digits, 16).ok()?;
        let [_, red, green, blue] = rgb.to_be_bytes();
        Some(Self { red, green, blue })
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| de::Error::custom("a color is written #rrggbb"))
    }
}

/// A text size, 1 to 7; 3 is normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct FontSize(u8);

impl FontSize {
    /// Checks a size.
    pub fn new(size: u8) -> Option<Self> {
        (1..=7).contains(&size).then_some(Self(size))
    }

    /// The size as a number.
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl Default for FontSize {
    fn default() -> Self {
        Self(3)
    }
}

impl<'de> Deserialize<'de> for FontSize {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let size = u8::deserialize(deserializer)?;
        Self::new(size).ok_or_else(|| de::Error::custom("a size is a number from 1 to 7"))
    }
}

/// The fonts everyone had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Font {
    /// Arial.
    Arial,
    /// Times New Roman.
    #[serde(rename = "Times New Roman")]
    TimesNewRoman,
    /// Courier New.
    #[serde(rename = "Courier New")]
    CourierNew,
    /// Comic Sans MS, of course.
    #[serde(rename = "Comic Sans MS")]
    ComicSansMs,
    /// Verdana.
    Verdana,
    /// Georgia.
    Georgia,
}

#[cfg(test)]
mod tests;
