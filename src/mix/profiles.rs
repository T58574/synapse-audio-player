//! Style profiles and DJ mixing strategies for automated podcast/set playback.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StyleId {
    Techno,
    Rap,
    Electronic,
    DnB,
    Phonk,
    Rock,
    Chill,
    Pop,
}

impl StyleId {
    pub fn as_str(&self) -> &'static str {
        match self {
            StyleId::Techno => "techno",
            StyleId::Rap => "rap",
            StyleId::Electronic => "electronic",
            StyleId::DnB => "dnb",
            StyleId::Phonk => "phonk",
            StyleId::Rock => "rock",
            StyleId::Chill => "chill",
            StyleId::Pop => "pop",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "techno" => Some(StyleId::Techno),
            "rap" => Some(StyleId::Rap),
            "electronic" => Some(StyleId::Electronic),
            "dnb" => Some(StyleId::DnB),
            "phonk" => Some(StyleId::Phonk),
            "rock" => Some(StyleId::Rock),
            "chill" => Some(StyleId::Chill),
            "pop" => Some(StyleId::Pop),
            _ => None,
        }
    }
}

/// Maps directly to `synapse-audio-engine`'s `set_automix_profile(mode, ...)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionMode {
    EqualPower = 0,
    LongBlend = 1,
    QuickCut = 2,
    FilterSweep = 3,
}

#[derive(Debug, Clone, Copy)]
pub struct StyleProfile {
    pub id: StyleId,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub mix_label: &'static str,
    pub gradient_from: u32,
    pub gradient_to: u32,
    pub dark_fg: bool,
    pub transition_mode: TransitionMode,
    pub crossfade_sec: f64,
    pub beat_sync: bool,
    pub bass_swap: bool,
    pub target_bpm_min: f64,
    pub target_bpm_max: f64,
}

pub const ALL_STYLE_PROFILES: &[StyleProfile] = &[
    StyleProfile {
        id: StyleId::Techno,
        title: "Техно & Клуб",
        subtitle: "Плотный бит, длинное сведение с bass-swap",
        mix_label: "Club Blend · 10с · Beat-Sync",
        gradient_from: 0x6C5CE7,
        gradient_to: 0xFD79A8,
        dark_fg: false,
        transition_mode: TransitionMode::LongBlend,
        crossfade_sec: 10.0,
        beat_sync: true,
        bass_swap: true,
        target_bpm_min: 122.0,
        target_bpm_max: 155.0,
    },
    StyleProfile {
        id: StyleId::Rap,
        title: "Рэп & Хип-Хоп",
        subtitle: "Чёткий переход без наложения вокала",
        mix_label: "Quick Cut · 2.5с",
        gradient_from: 0xF6C84C,
        gradient_to: 0xE85D75,
        dark_fg: true,
        transition_mode: TransitionMode::QuickCut,
        crossfade_sec: 2.5,
        beat_sync: false,
        bass_swap: false,
        target_bpm_min: 75.0,
        target_bpm_max: 115.0,
    },
    StyleProfile {
        id: StyleId::Electronic,
        title: "Электроника & Хаус",
        subtitle: "Плавный бленд по тактам и гармонии",
        mix_label: "Long Blend · 8с · Beat-Sync",
        gradient_from: 0x2E5CFF,
        gradient_to: 0x1BC5BD,
        dark_fg: false,
        transition_mode: TransitionMode::LongBlend,
        crossfade_sec: 8.0,
        beat_sync: true,
        bass_swap: true,
        target_bpm_min: 115.0,
        target_bpm_max: 138.0,
    },
    StyleProfile {
        id: StyleId::DnB,
        title: "Drum & Bass",
        subtitle: "Скоростное сведение в темп с заменой баса",
        mix_label: "DnB Blend · 8с · Beat-Sync",
        gradient_from: 0x5CE1E6,
        gradient_to: 0xB8F27C,
        dark_fg: true,
        transition_mode: TransitionMode::LongBlend,
        crossfade_sec: 8.0,
        beat_sync: true,
        bass_swap: true,
        target_bpm_min: 160.0,
        target_bpm_max: 185.0,
    },
    StyleProfile {
        id: StyleId::Phonk,
        title: "Фонк & Тёмный бит",
        subtitle: "Агрессивный бас и плотные склейки",
        mix_label: "Punchy Cut · 3.5с · Beat-Sync",
        gradient_from: 0x9B51E0,
        gradient_to: 0xFF4D6D,
        dark_fg: false,
        transition_mode: TransitionMode::QuickCut,
        crossfade_sec: 3.5,
        beat_sync: true,
        bass_swap: false,
        target_bpm_min: 115.0,
        target_bpm_max: 145.0,
    },
    StyleProfile {
        id: StyleId::Rock,
        title: "Рок & Панк",
        subtitle: "Живой драйв и короткие стыки без каши",
        mix_label: "Quick Cut · 2.5с",
        gradient_from: 0xFF9A62,
        gradient_to: 0xF45B93,
        dark_fg: true,
        transition_mode: TransitionMode::QuickCut,
        crossfade_sec: 2.5,
        beat_sync: false,
        bass_swap: false,
        target_bpm_min: 100.0,
        target_bpm_max: 170.0,
    },
    StyleProfile {
        id: StyleId::Chill,
        title: "Чилл & Лоуфай",
        subtitle: "Мягкий фильтр-переход для фона и фокуса",
        mix_label: "Filter Sweep · 7с",
        gradient_from: 0x7AF5C8,
        gradient_to: 0x6CB4FF,
        dark_fg: true,
        transition_mode: TransitionMode::FilterSweep,
        crossfade_sec: 7.0,
        beat_sync: false,
        bass_swap: false,
        target_bpm_min: 65.0,
        target_bpm_max: 112.0,
    },
    StyleProfile {
        id: StyleId::Pop,
        title: "Поп & Дэнс",
        subtitle: "Радио-микс с выровненным темпом",
        mix_label: "Filter Sweep · 5с · Beat-Sync",
        gradient_from: 0xF8EE5E,
        gradient_to: 0xF49BE2,
        dark_fg: true,
        transition_mode: TransitionMode::FilterSweep,
        crossfade_sec: 5.0,
        beat_sync: true,
        bass_swap: false,
        target_bpm_min: 100.0,
        target_bpm_max: 132.0,
    },
];

pub fn profile_for(id: StyleId) -> &'static StyleProfile {
    ALL_STYLE_PROFILES
        .iter()
        .find(|p| p.id == id)
        .unwrap_or(&ALL_STYLE_PROFILES[0])
}
