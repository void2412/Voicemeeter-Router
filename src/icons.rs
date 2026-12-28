//! The icons a strip or bus can have.

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::rgb;

pub struct LineIcon {
    /// Its name in the settings file.
    pub key: &'static str,
    pub title: &'static str,
    image: IconName,
    color: u32,
}

const fn icon(key: &'static str, title: &'static str, image: IconName, color: u32) -> LineIcon {
    LineIcon { key, title, image, color }
}

impl LineIcon {
    pub fn colored(&self) -> Icon {
        Icon::new(self.image).text_color(rgb(self.color))
    }
}

/// None is red: that is for what is muted.
pub static ICONS: [LineIcon; 18] = [
    icon("microphone", "Microphone", IconName::Mic, 0xffa94d),
    icon("headphones", "Headphones", IconName::Headphones, 0x74c0fc),
    icon("speaker", "Speaker", IconName::Speaker, 0xb197fc),
    icon("system", "System", IconName::Monitor, 0x4dabf7),
    icon("music", "Music", IconName::Music, 0xf783ac),
    icon("browser", "Browser", IconName::Globe, 0x3bc9db),
    icon("voice-chat", "Voice chat", IconName::MessagesSquare, 0x9775fa),
    icon("sound-effects", "Sound effects", IconName::AudioWaveform, 0xffd43b),
    icon("game", "Game", IconName::Gamepad2, 0x69db7c),
    icon("stream", "Stream", IconName::Radio, 0xda77f2),
    icon("video", "Video", IconName::Clapperboard, 0xffc078),
    icon("camera", "Camera", IconName::Video, 0x66d9e8),
    icon("alerts", "Alerts", IconName::Bell, 0xfcc419),
    icon("phone", "Phone", IconName::Phone, 0x38d9a9),
    icon("instrument", "Instrument", IconName::Guitar, 0xe8a06a),
    icon("reader", "Reader", IconName::BookOpen, 0xa9e34b),
    icon("cable", "Cable", IconName::Cable, 0xadb5bd),
    icon("star", "Star", IconName::Star, 0xffe066),
];

pub fn find(key: &str) -> Option<&'static LineIcon> {
    ICONS.iter().find(|icon| icon.key == key)
}
