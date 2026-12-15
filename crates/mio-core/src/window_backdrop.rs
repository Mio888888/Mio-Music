//! What the main window's background shows: the living atmosphere, a flat colour, the cover of
//! the song, a blurred desktop, or the user's own pictures and videos. The full player has its
//! own background effect (`background_config`) and is not touched by this.
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Most pictures and videos the rotation holds.
pub const MAX_MEDIA: usize = 64;
/// Seconds a picture stays before the next one fades in.
pub const INTERVALS: [u32; 6] = [10, 30, 60, 300, 900, 3600];

// A malformed new field must not erase the older, valid preferences.
pub fn deserialize<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<WindowBackdrop, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value::<WindowBackdrop>(value)
        .map(WindowBackdrop::validated)
        .unwrap_or_default())
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The animated atmosphere: clouds and waves over the painted canvas.
    #[default]
    Living,
    /// The canvas in the theme colour (the cover's, while the cover-colour theme is on).
    Theme,
    /// The cover of the song that is on, filling the window.
    Song,
    White,
    Black,
    /// The desktop behind the window, blurred. Only where the system can do it.
    Acrylic,
    /// The user's pictures and videos.
    Custom,
}

impl Kind {
    pub const ALL: [Self; 7] = [
        Self::Living,
        Self::Theme,
        Self::Song,
        Self::White,
        Self::Black,
        Self::Acrylic,
        Self::Custom,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Living => "living",
            Self::Theme => "theme",
            Self::Song => "song",
            Self::White => "white",
            Self::Black => "black",
            Self::Acrylic => "acrylic",
            Self::Custom => "custom",
        }
    }
    /// The blurred desktop is drawn by the system's compositor: Windows and macOS have it.
    pub fn available(self) -> bool {
        match self {
            Self::Acrylic => cfg!(any(target_os = "windows", target_os = "macos")),
            _ => true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Medium {
    Image,
    Video,
}

/// What a file is by its extension: a picture the image decoders read, or an H.264 video in an
/// MP4/MOV container.
pub fn medium(path: &Path) -> Option<Medium> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" => Some(Medium::Image),
        "mp4" | "m4v" | "mov" => Some(Medium::Video),
        _ => None,
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowBackdrop {
    pub kind: Kind,
    /// Absolute paths of the pictures and videos of [`Kind::Custom`], in rotation order.
    pub media: Vec<String>,
    /// Seconds a picture is shown; a video plays to its end (or loops when it is alone).
    pub interval: u32,
    /// How much black lies over a picture, a cover or a video so the interface stays readable.
    pub dim: f32,
}

impl Default for WindowBackdrop {
    fn default() -> Self {
        Self {
            kind: Kind::Living,
            media: Vec::new(),
            interval: 60,
            dim: 0.25,
        }
    }
}

impl WindowBackdrop {
    pub fn validated(mut self) -> Self {
        if !self.kind.available() {
            self.kind = Kind::Living;
        }
        self.media.retain(|path| medium(Path::new(path)).is_some());
        self.media.truncate(MAX_MEDIA);
        self.interval = self.interval.clamp(5, 24 * 3600);
        self.dim = if self.dim.is_finite() {
            self.dim.clamp(0., 0.8)
        } else {
            Self::default().dim
        };
        self
    }
    /// The window is dark glass over a dark ground (white ink) for every kind but the white one.
    pub fn light_ground(&self) -> bool {
        self.kind == Kind::White
    }
}
