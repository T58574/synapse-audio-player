//! Style Mix Cards & VirtualDJ-style Dual-Deck Auto-DJ Visualizer view.

use super::RootView;
use crate::audio::{DeckLiveStateC, DeckWaveformWindow};
use crate::mix::StyleCard;
use crate::state::TrackItem;
use crate::ui::format::{format_duration, format_total_duration};
use crate::ui::theme;

use gpui_kit::component::{h_flex, v_flex, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

fn plural_tracks(count: usize) -> String {
    let mod100 = count % 100;
    let mod10 = count % 10;
    let word = if (11..=14).contains(&mod100) {
        "треков"
    } else {
        match mod10 {
            1 => "трек",
            2..=4 => "трека",
            _ => "треков",
        }
    };
    format!("{count} {word}")
}

fn plural_styles(count: usize) -> String {
    let mod100 = count % 100;
    let mod10 = count % 10;
    let word = if (11..=14).contains(&mod100) {
        "стилей"
    } else {
        match mod10 {
            1 => "стиль",
            2..=4 => "стиля",
            _ => "стилей",
        }
    };
    format!("{count} {word}")
}

pub fn view(root: &RootView, cx: &mut Context<RootView>) -> impl IntoElement {
    let app = root.app.clone();
    let state = app.read(cx);

    let bg = theme::c(theme::C_BG);
    let text = theme::c(theme::C_TEXT);
    let dim = theme::c(theme::C_TEXT_DIM);
    let border = theme::c(theme::C_BORDER);
    let surface = theme::c(theme::C_SURFACE);

    let cards: Vec<StyleCard> = state.style_cards.clone();
    let active_style = state.active_mix_style;
    let is_playing = state.playback.playing;
    let total_tracks = state.tracks.len();
    let mix_bars = state.mix_bars;
    let decks_live = state.deck_live;
    let decks_wf = state.deck_waveforms.clone();
    let deck_tracks = state.player.deck_tracks.clone();
    let next_track = state.player.queue.front().cloned();

    let active_badge = active_style.map(|sid| {
        let profile = crate::mix::profiles::profile_for(sid);
        format!("В эфире: {} · {}", profile.title, profile.mix_label)
    });

    v_flex()
        .size_full()
        .bg(bg)
        .child(
            h_flex()
                .px_5()
                .py_4()
                .justify_between()
                .items_center()
                .border_b_1()
                .border_color(border)
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            h_flex()
                                .gap_3()
                                .items_baseline()
                                .child(
                                    div()
                                        .text_size(px(20.))
                                        .font_bold()
                                        .text_color(text)
                                        .child("DJ Миксы"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(dim)
                                        .child(format!(
                                            "{} · {}",
                                            plural_styles(cards.len()),
                                            plural_tracks(total_tracks)
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(dim)
                                .child("Авто-DJ с фазовой синхронизацией по тактам и 24dB/oct Linkwitz-Riley bass-swap"),
                        ),
                )
                .when_some(active_badge, |this, badge| {
                    this.child(
                        div()
                            .px_3()
                            .py_1p5()
                            .rounded_full()
                            .bg(surface)
                            .border_1()
                            .border_color(text.opacity(0.25))
                            .text_xs()
                            .font_family(theme::FONT_MONO)
                            .text_color(text)
                            .child(badge),
                    )
                }),
        )
        .child(
            div()
                .id("mixes-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_5()
                .child(
                    v_flex()
                        .w_full()
                        .gap_5()
                        // VirtualDJ-style Dual-Deck Live Console
                        .child(render_dual_deck_console(
                            decks_live,
                            decks_wf,
                            deck_tracks,
                            next_track,
                            mix_bars,
                            app.clone(),
                        ))
                        // Style Cards Grid
                        .when(cards.is_empty(), |this| {
                            this.child(
                                div()
                                    .py_12()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .text_color(dim)
                                    .child("Добавь музыку в библиотеку, чтобы появились карточки стилей"),
                            )
                        })
                        .when(!cards.is_empty(), |this| {
                            this.child(
                                div()
                                    .w_full()
                                    .grid()
                                    .grid_cols(2)
                                    .gap_4()
                                    .children(cards.into_iter().map(|card| {
                                        let is_active = active_style == Some(card.profile.id);
                                        render_style_card(card, is_active, is_playing, app.clone())
                                    })),
                            )
                        }),
                ),
        )
}

fn render_dual_deck_console(
    live: [DeckLiveStateC; 2],
    wf: [DeckWaveformWindow; 2],
    tracks: [Option<TrackItem>; 2],
    next_track: Option<TrackItem>,
    mix_bars: i32,
    app: Entity<crate::ui::state::AppState>,
) -> impl IntoElement {
    let surface = theme::c(theme::C_SURFACE);
    let border = theme::c(theme::C_BORDER);
    let text = theme::c(theme::C_TEXT);
    let dim = theme::c(theme::C_TEXT_DIM);

    let mixer_state = live[0].mixer_state;
    let is_transitioning = mixer_state == 1 || mixer_state == 3;
    let progress = live[0].transition_progress.clamp(0.0, 1.0);
    let total_bars = live[0].transition_bars.max(4);
    let current_bar = ((progress * total_bars as f64).floor() as i32 + 1).min(total_bars);

    let phase_text = if is_transitioning {
        let dir = if mixer_state == 1 { "A → B" } else { "B → A" };
        let eq_phase = if progress < 0.50 {
            "INCOMING LOW KILL"
        } else {
            "BASS SWAPPED"
        };
        format!("SYNC LOCKED · {dir} · ТАКТ {current_bar}/{total_bars} · {eq_phase}")
    } else if live[0].is_playing != 0 || live[1].is_playing != 0 {
        if let Some(ref next) = next_track {
            format!(
                "AUTO-DJ READY · Далее: {} — {} ({:.0} BPM · {})",
                next.artist, next.title, next.bpm, next.key_signature
            )
        } else {
            "AUTO-DJ READY · Выбери карточку стиля ниже".to_string()
        }
    } else {
        "DUAL-DECK ENGINE · Запусти любой стиль для автосведения".to_string()
    };

    let app_mix_now = app.clone();

    v_flex()
        .w_full()
        .rounded_2xl()
        .bg(surface)
        .border_1()
        .border_color(if is_transitioning {
            rgb(0x6C5CE7).into()
        } else {
            border
        })
        .p_4()
        .gap_3()
        // Top control strip: status + bar-length selector + Mix Now trigger
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap_3()
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .w(px(8.))
                                .h(px(8.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(if is_transitioning {
                                    rgb(0xFD79A8)
                                } else {
                                    rgb(0x38BDF8)
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_xs()
                                .font_family(theme::FONT_MONO)
                                .text_color(if is_transitioning { text } else { dim })
                                .child(phase_text),
                        ),
                )
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .flex_shrink_0()
                        .children([4, 8, 16].into_iter().map(|bars| {
                            let active = mix_bars == bars;
                            let app_b = app.clone();
                            div()
                                .id(SharedString::from(format!("mix-bars-{bars}")))
                                .px_2p5()
                                .py_1()
                                .rounded_lg()
                                .cursor_pointer()
                                .text_xs()
                                .font_family(theme::FONT_MONO)
                                .bg(if active {
                                    text
                                } else {
                                    theme::c(theme::C_SURFACE_HI)
                                })
                                .text_color(if active { surface } else { dim })
                                .hover(|this| this.opacity(0.88))
                                .on_click(move |_, _, cx| {
                                    app_b.update(cx, |state, cx| {
                                        state.set_mix_bars(bars);
                                        cx.notify();
                                    });
                                })
                                .child(format!("{bars}T"))
                        }))
                        .child(
                            div()
                                .id("btn-mix-now")
                                .ml_1()
                                .px_3()
                                .py_1()
                                .rounded_lg()
                                .cursor_pointer()
                                .bg(rgb(0x6C5CE7))
                                .text_xs()
                                .font_bold()
                                .text_color(text)
                                .hover(|this| this.opacity(0.9))
                                .on_click(move |_, _, cx| {
                                    app_mix_now.update(cx, |state, cx| {
                                        state.trigger_mix_now();
                                        cx.notify();
                                    });
                                })
                                .child("⚡ Свести сейчас"),
                        ),
                ),
        )
        // Transition progress bar when mixing
        .when(is_transitioning, |this| {
            this.child(
                div()
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(theme::c(theme::C_SURFACE_HI))
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(relative(progress as f32))
                            .bg(linear_gradient(
                                90.0,
                                linear_color_stop(rgb(0x38BDF8).into(), 0.0),
                                linear_color_stop(rgb(0xFD79A8).into(), 1.0),
                            )),
                    ),
            )
        })
        // Deck A (top)
        .child(render_deck_strip(
            "DECK A",
            0x38BDF8,
            live[0],
            &wf[0],
            tracks[0].as_ref(),
        ))
        // Deck B (bottom)
        .child(render_deck_strip(
            "DECK B",
            0xFD79A8,
            live[1],
            &wf[1],
            tracks[1].as_ref(),
        ))
}

fn render_deck_strip(
    label: &'static str,
    accent_hex: u32,
    live: DeckLiveStateC,
    wf: &DeckWaveformWindow,
    track: Option<&TrackItem>,
) -> impl IntoElement {
    let accent: Hsla = rgb(accent_hex).into();
    let text = theme::c(theme::C_TEXT);
    let dim = theme::c(theme::C_TEXT_DIM);
    let scope_bg: Hsla = rgb(0x0A0A09).into();
    let playing = live.is_playing != 0;

    let title = track
        .map(|t| t.title.as_str())
        .unwrap_or("Пустая дека");
    let artist = track
        .map(|t| t.artist.as_str())
        .unwrap_or("Ожидание трека");
    let key = track
        .map(|t| t.key_signature.as_str())
        .filter(|k| !k.is_empty())
        .unwrap_or("--");

    let tempo_pct = (live.tempo_ratio - 1.0) * 100.0;
    let bpm_str = if live.duration_sec > 0.0 {
        if tempo_pct.abs() >= 0.05 {
            format!("{:.1} BPM ({:+.1}%)", live.effective_bpm, tempo_pct)
        } else {
            format!("{:.1} BPM", live.effective_bpm)
        }
    } else {
        "-- BPM".to_string()
    };

    let time_str = if live.duration_sec > 0.0 {
        format!(
            "{} / {}",
            format_duration(live.position_sec),
            format_duration(live.duration_sec)
        )
    } else {
        "00:00 / 00:00".to_string()
    };

    h_flex()
        .w_full()
        .gap_3()
        .items_stretch()
        // Left deck info & EQ isolator meters
        .child(
            v_flex()
                .w(px(210.))
                .flex_shrink_0()
                .rounded_xl()
                .bg(theme::c(theme::C_BG))
                .border_1()
                .border_color(if playing {
                    accent.opacity(0.45)
                } else {
                    theme::c(theme::C_BORDER)
                })
                .px_3()
                .py_2()
                .justify_between()
                .gap_1()
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .font_bold()
                                .font_family(theme::FONT_MONO)
                                .text_color(if playing { accent } else { dim })
                                .child(label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::FONT_MONO)
                                .text_color(text)
                                .child(format!("{bpm_str} · {key}")),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .overflow_hidden()
                        .text_xs()
                        .font_bold()
                        .text_color(if playing { text } else { dim })
                        .child(format!("{artist} — {title}")),
                )
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .gap_1p5()
                        .child(render_eq_pill("LOW", live.eq_bass, 0xFF4D6D))
                        .child(render_eq_pill("MID", live.eq_mid, 0x38BDF8))
                        .child(render_eq_pill("HI", live.eq_treble, 0xA78BFA))
                        .child(
                            div()
                                .text_size(px(10.))
                                .font_family(theme::FONT_MONO)
                                .text_color(dim)
                                .child(time_str),
                        ),
                ),
        )
        // Right: VirtualDJ-style scrolling RGB waveform + beatgrid + center playhead
        .child(render_rgb_waveform_scope(live, wf, accent, scope_bg))
}

fn render_eq_pill(label: &'static str, gain: f32, color_hex: u32) -> impl IntoElement {
    let killed = gain < 0.08;
    let color: Hsla = rgb(color_hex).into();
    let pct = gain.clamp(0.0, 1.0);
    h_flex()
        .gap_1()
        .items_center()
        .child(
            div()
                .text_size(px(9.))
                .font_family(theme::FONT_MONO)
                .text_color(if killed {
                    rgb(0xFF4D6D).into()
                } else {
                    theme::c(theme::C_TEXT_DIM)
                })
                .child(if killed && label == "LOW" {
                    "KILL"
                } else {
                    label
                }),
        )
        .child(
            div()
                .w(px(18.))
                .h(px(5.))
                .rounded_full()
                .bg(theme::c(theme::C_SURFACE_HI))
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(pct))
                        .bg(if killed {
                            rgb(0xFF4D6D).into()
                        } else {
                            color
                        }),
                ),
        )
}

fn render_rgb_waveform_scope(
    live: DeckLiveStateC,
    wf: &DeckWaveformWindow,
    accent: Hsla,
    scope_bg: Hsla,
) -> impl IntoElement {
    const WINDOW_SEC: f64 = 12.0;
    let bins = wf.low.len().min(wf.mid.len()).min(wf.high.len());
    let has_audio = bins > 0 && live.duration_sec > 0.0;
    let beat_period = if live.bpm >= 40.0 {
        60.0 / live.bpm
    } else {
        0.5
    };
    let start_sec = live.position_sec - WINDOW_SEC * 0.5;
    let step_sec = if bins > 0 {
        WINDOW_SEC / bins as f64
    } else {
        0.1
    };

    div()
        .flex_1()
        .min_w_0()
        .h(px(76.))
        .rounded_xl()
        .bg(scope_bg)
        .border_1()
        .border_color(theme::c(theme::C_BORDER))
        .overflow_hidden()
        .relative()
        .when(!has_audio, |this| {
            this.child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_family(theme::FONT_MONO)
                    .text_color(theme::c(theme::C_TEXT_DIM).opacity(0.5))
                    .child("— WAVEFORM STANDBY —"),
            )
        })
        .when(has_audio, |this| {
            this.child(
                h_flex()
                    .size_full()
                    .items_center()
                    .gap(px(1.))
                    .px_1()
                    .children((0..bins).map(|i| {
                        let l = wf.low[i] * live.eq_bass.clamp(0.15, 1.0);
                        let m = wf.mid[i] * live.eq_mid.clamp(0.15, 1.0);
                        let h = wf.high[i] * live.eq_treble.clamp(0.15, 1.0);
                        let amp = (l * 0.55 + m * 0.35 + h * 0.25).clamp(0.04, 1.0);
                        let bar_h = (amp * 64.0).max(3.0);

                        // RGB frequency coloring (VirtualDJ style):
                        // Red/Magenta = Kick/Sub, Cyan/Teal = Synth/Mid, Violet/White = Hats/High
                        let bar_color: Hsla = if l >= m && l >= h {
                            rgb(0xFF4D6D).into()
                        } else if m >= h {
                            rgb(0x38BDF8).into()
                        } else {
                            rgb(0xC4B5FD).into()
                        };

                        // Check if this bin crosses a beat or 4-beat bar line
                        let t0 = start_sec + i as f64 * step_sec;
                        let t1 = t0 + step_sec;
                        let b0 = ((t0 - live.beat_offset_sec) / beat_period).floor() as i64;
                        let b1 = ((t1 - live.beat_offset_sec) / beat_period).floor() as i64;
                        let is_beat = t0 >= 0.0 && b1 > b0;
                        let is_bar = is_beat && (b1.rem_euclid(4) == 0);

                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .relative()
                            .when(is_beat, |cell| {
                                cell.border_l_1().border_color(if is_bar {
                                    theme::c(theme::C_TEXT).opacity(0.32)
                                } else {
                                    theme::c(theme::C_TEXT).opacity(0.10)
                                })
                            })
                            .child(
                                div()
                                    .w_full()
                                    .h(px(bar_h))
                                    .rounded_sm()
                                    .bg(bar_color.opacity(if i < bins / 2 { 0.48 } else { 0.92 })),
                            )
                    })),
            )
        })
        // Center VirtualDJ Playhead Needle
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(0.5))
                .w(px(2.))
                .bg(accent),
        )
}

fn render_style_card(
    card: StyleCard,
    is_active: bool,
    is_playing: bool,
    app: Entity<crate::ui::state::AppState>,
) -> impl IntoElement {
    let profile = card.profile;
    let style_id = profile.id;

    let fg = if profile.dark_fg {
        theme::c(theme::C_SURFACE)
    } else {
        theme::c(theme::C_TEXT)
    };
    let fg_dim = fg.opacity(0.76);
    let badge_bg = fg.opacity(if profile.dark_fg { 0.12 } else { 0.18 });
    let btn_bg = fg;
    let btn_fg = if profile.dark_fg {
        theme::c(theme::C_TEXT)
    } else {
        theme::c(theme::C_SURFACE)
    };

    let stats_text = format!(
        "{} · ~{} BPM · {}",
        plural_tracks(card.track_count),
        card.avg_bpm as i64,
        format_total_duration(card.total_duration_sec),
    );

    let play_icon = if is_active && is_playing { "↻" } else { "▶" };

    div()
        .id(SharedString::from(format!("style-card-{}", style_id.as_str())))
        .w_full()
        .h(px(184.))
        .rounded_2xl()
        .overflow_hidden()
        .p_5()
        .cursor_pointer()
        .flex()
        .flex_col()
        .justify_between()
        .bg(linear_gradient(
            138.0,
            linear_color_stop(theme::c(profile.gradient_from), 0.0),
            linear_color_stop(theme::c(profile.gradient_to), 1.0),
        ))
        .border_2()
        .border_color(if is_active {
            theme::c(theme::C_TEXT)
        } else {
            theme::c(theme::C_BG).opacity(0.0)
        })
        .hover(|this| this.opacity(0.94))
        .on_click(move |_, _, cx| {
            app.update(cx, |state, cx| {
                state.start_style_mix(style_id);
                cx.notify();
            });
        })
        // Top row: mix strategy badge + active indicator
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .bg(badge_bg)
                        .text_xs()
                        .font_family(theme::FONT_MONO)
                        .text_color(fg)
                        .child(profile.mix_label),
                )
                .when(is_active, |this| {
                    this.child(
                        div()
                            .px_2()
                            .py_0p5()
                            .rounded_full()
                            .bg(btn_bg)
                            .text_xs()
                            .font_bold()
                            .text_color(btn_fg)
                            .child("ON AIR"),
                    )
                }),
        )
        // Middle: title & subtitle
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_size(px(22.))
                        .font_bold()
                        .text_color(fg)
                        .child(profile.title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(fg_dim)
                        .child(profile.subtitle),
                ),
        )
        // Bottom: stats + compact circular play button
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_xs()
                        .font_family(theme::FONT_MONO)
                        .text_color(fg_dim)
                        .child(stats_text),
                )
                .child(
                    div()
                        .w(px(36.))
                        .h(px(36.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(btn_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .font_bold()
                        .text_color(btn_fg)
                        .child(play_icon),
                ),
        )
}
