//! Style Mix Cards & Traktor-style GPU Dual-Track Waveform View.

use super::RootView;
use crate::audio::{DeckLiveStateC, DeckWaveformWindow};
use crate::mix::StyleCard;
use crate::state::TrackItem;
use crate::ui::format::format_total_duration;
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

    let cards: Vec<StyleCard> = state.style_cards.clone();
    let active_style = state.active_mix_style;
    let is_playing = state.playback.playing;
    let total_tracks = state.tracks.len();
    let show_waves = state.show_mix_waves;
    let active_slot = state.player.active_slot;
    let other_slot = 1 - active_slot;
    let decks_live = state.deck_live;
    let decks_wf = state.deck_waveforms.clone();
    let deck_tracks = state.player.deck_tracks.clone();

    let has_active_wave =
        decks_live[active_slot].duration_sec > 0.0 || decks_live[other_slot].duration_sec > 0.0;

    v_flex()
        .size_full()
        .bg(bg)
        .child(
            h_flex()
                .px_5()
                .py_4()
                .gap_3()
                .items_baseline()
                .border_b_1()
                .border_color(border)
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
                .id("mixes-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p_5()
                .child(
                    v_flex()
                        .w_full()
                        .gap_5()
                        // Traktor-style clean dual-track GPU waveform strip (hidden when disabled or idle)
                        .when(show_waves && has_active_wave, |this| {
                            this.child(render_dual_waveform_panel(
                                decks_live[active_slot],
                                decks_wf[active_slot].clone(),
                                deck_tracks[active_slot].clone(),
                                decks_live[other_slot],
                                decks_wf[other_slot].clone(),
                                deck_tracks[other_slot].clone(),
                            ))
                        })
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

fn render_dual_waveform_panel(
    top_live: DeckLiveStateC,
    top_wf: DeckWaveformWindow,
    top_track: Option<TrackItem>,
    bottom_live: DeckLiveStateC,
    bottom_wf: DeckWaveformWindow,
    bottom_track: Option<TrackItem>,
) -> impl IntoElement {
    let border = theme::c(theme::C_BORDER);
    let panel_bg: Hsla = rgb(0x0A0A09).into();
    let is_mixing = top_live.mixer_state == 1 || top_live.mixer_state == 3;

    v_flex()
        .w_full()
        .rounded_2xl()
        .bg(panel_bg)
        .border_1()
        .border_color(if is_mixing {
            rgb(0x38BDF8).into()
        } else {
            border
        })
        .overflow_hidden()
        .child(render_wave_lane(top_live, top_wf, top_track, 0x38BDF8, true))
        .child(div().w_full().h(px(1.)).bg(border.opacity(0.6)))
        .child(render_wave_lane(
            bottom_live,
            bottom_wf,
            bottom_track,
            0xFD79A8,
            false,
        ))
}

fn render_wave_lane(
    live: DeckLiveStateC,
    wf: DeckWaveformWindow,
    track: Option<TrackItem>,
    needle_hex: u32,
    is_primary: bool,
) -> impl IntoElement {
    let text = theme::c(theme::C_TEXT);
    let dim = theme::c(theme::C_TEXT_DIM);
    let needle_color: Hsla = rgb(needle_hex).into();

    let title_str = track
        .as_ref()
        .map(|t| format!("{} — {}", t.artist, t.title))
        .unwrap_or_default();

    let bpm_str = if live.duration_sec > 0.0 && live.effective_bpm >= 40.0 {
        format!("{:.0} BPM", live.effective_bpm)
    } else {
        String::new()
    };

    div()
        .w_full()
        .h(px(72.))
        .relative()
        .overflow_hidden()
        // GPU-accelerated waveform canvas (single paint pass, 0 DOM bars)
        .child(render_gpu_waveform_canvas(live, wf, needle_color))
        // Minimal floating track title & BPM overlay
        .when(!title_str.is_empty(), |this| {
            this.child(
                h_flex()
                    .absolute()
                    .top(px(6.))
                    .left(px(10.))
                    .right(px(10.))
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_xs()
                            .font_semibold()
                            .text_color(if is_primary || live.is_playing != 0 {
                                text.opacity(0.92)
                            } else {
                                dim.opacity(0.78)
                            })
                            .child(title_str),
                    )
                    .when(!bpm_str.is_empty(), |row| {
                        row.child(
                            div()
                                .flex_shrink_0()
                                .text_xs()
                                .font_family(theme::FONT_MONO)
                                .text_color(dim.opacity(0.8))
                                .child(bpm_str),
                        )
                    }),
            )
        })
}

fn blend_traktor_rgb(l: f32, m: f32, h: f32) -> Hsla {
    // Smooth frequency-weighted RGB blend (no discrete color snapping / flashing):
    // Low/kick -> crimson-coral, Mid/synth -> electric cyan, High/hats -> crisp ice-white
    let w_l = l * 1.15;
    let w_m = m * 1.05;
    let w_h = h * 0.90;
    let total = (w_l + w_m + w_h).max(1e-4);
    let r = ((w_l * 1.00 + w_m * 0.13 + w_h * 0.88) / total).clamp(0.0, 1.0);
    let g = ((w_l * 0.24 + w_m * 0.83 + w_h * 0.92) / total).clamp(0.0, 1.0);
    let b = ((w_l * 0.36 + w_m * 0.93 + w_h * 0.98) / total).clamp(0.0, 1.0);
    Rgba { r, g, b, a: 1.0 }.into()
}

fn render_gpu_waveform_canvas(
    live: DeckLiveStateC,
    wf: DeckWaveformWindow,
    needle_color: Hsla,
) -> impl IntoElement {
    const WINDOW_SEC: f64 = 8.0;

    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            if width <= 2.0 || height <= 2.0 {
                return;
            }

            let origin_x = f32::from(bounds.origin.x);
            let origin_y = f32::from(bounds.origin.y);
            let center_y = origin_y + height * 0.56;
            let max_half_h = (height * 0.38).max(4.0);
            let grid_color: Hsla = rgb(0xFFFFFF).into();

            // Subtle horizontal zero-crossing axis
            window.paint_quad(fill(
                Bounds::new(
                    point(px(origin_x), px(center_y - 0.5)),
                    size(px(width), px(1.0)),
                ),
                grid_color.opacity(0.08),
            ));

            let bins = wf.low.len().min(wf.mid.len()).min(wf.high.len());
            if bins > 0 && live.duration_sec > 0.0 {
                let beat_period = if live.bpm >= 40.0 {
                    60.0 / live.bpm
                } else {
                    0.5
                };
                let center_sec = if live.is_playing != 0 {
                    live.position_sec
                } else if live.drop_in_sec > 0.0 {
                    live.drop_in_sec
                } else {
                    0.0
                };
                let start_sec = center_sec - WINDOW_SEC * 0.5;
                let col_w = width / bins as f32;
                let draw_w = col_w + 0.5;

                let bass_scale = live.eq_bass.clamp(0.10, 1.0);
                let mid_scale = live.eq_mid.clamp(0.10, 1.0);
                let high_scale = live.eq_treble.clamp(0.10, 1.0);
                let core_color: Hsla = rgb(0xFF4D6D).into();

                // 1. Beat & 4-beat bar gridlines (exact sub-pixel x, no bin-aliasing jitter)
                if beat_period > 0.1 {
                    let first_beat =
                        ((start_sec - live.beat_offset_sec) / beat_period).ceil() as i64;
                    let end_sec = start_sec + WINDOW_SEC;
                    let last_beat =
                        ((end_sec - live.beat_offset_sec) / beat_period).floor() as i64;
                    for b in first_beat.max(0)..=last_beat {
                        let t = live.beat_offset_sec + b as f64 * beat_period;
                        let frac = ((t - start_sec) / WINDOW_SEC) as f32;
                        if (0.0..=1.0).contains(&frac) {
                            let is_bar = b.rem_euclid(4) == 0;
                            let alpha = if is_bar { 0.20 } else { 0.06 };
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(px(origin_x + frac * width), px(origin_y)),
                                    size(px(1.0), px(height)),
                                ),
                                grid_color.opacity(alpha),
                            ));
                        }
                    }
                }

                // 2. Continuous 2-layer 3-band waveform silhouette
                for i in 0..bins {
                    let x = origin_x + i as f32 * col_w;
                    let l = wf.low[i] * bass_scale;
                    let m = wf.mid[i] * mid_scale;
                    let h = wf.high[i] * high_scale;

                    // Punchy envelope curve so kicks stand out and breakdowns visibly thin out
                    let raw_peak = (l * 0.52 + m * 0.34 + h * 0.24).clamp(0.0, 1.0);
                    let shaped = raw_peak.powf(1.45);
                    let half_h = (shaped * max_half_h).max(1.0);

                    let color = blend_traktor_rgb(l, m, h);
                    let opacity = if live.is_playing == 0 {
                        0.72
                    } else if i < bins / 2 {
                        0.40
                    } else {
                        0.92
                    };

                    // Outer full-spectrum body
                    window.paint_quad(fill(
                        Bounds::new(
                            point(px(x), px(center_y - half_h)),
                            size(px(draw_w), px(half_h * 2.0)),
                        ),
                        color.opacity(opacity),
                    ));

                    // Inner warm low/kick core (makes kick drums & breakdowns immediately readable)
                    let low_core = (l.powf(1.65) * max_half_h * 0.62).min(half_h);
                    if low_core > 1.5 {
                        window.paint_quad(fill(
                            Bounds::new(
                                point(px(x), px(center_y - low_core)),
                                size(px(draw_w), px(low_core * 2.0)),
                            ),
                            core_color.opacity(opacity * 0.65),
                        ));
                    }
                }

                // 3. Cue marker for target drop / breakdown swap point if inside window
                let cue_sec = if live.is_playing != 0 {
                    live.outro_phrase_sec
                } else {
                    live.drop_in_sec
                };
                if cue_sec > 0.5 {
                    let frac = ((cue_sec - start_sec) / WINDOW_SEC) as f32;
                    if (0.0..=1.0).contains(&frac) {
                        let cue_color: Hsla = rgb(0xFBBF24).into();
                        window.paint_quad(fill(
                            Bounds::new(
                                point(px(origin_x + frac * width - 1.0), px(origin_y)),
                                size(px(2.0), px(height)),
                            ),
                            cue_color.opacity(0.85),
                        ));
                    }
                }
            }

            // Center playhead needle
            let needle_x = origin_x + width * 0.5 - 1.0;
            window.paint_quad(fill(
                Bounds::new(point(px(needle_x), px(origin_y)), size(px(2.0), px(height))),
                needle_color.opacity(0.95),
            ));
        },
    )
    .size_full()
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
    let fg_dim = fg.opacity(0.78);
    let btn_bg = fg;
    let btn_fg = if profile.dark_fg {
        theme::c(theme::C_TEXT)
    } else {
        theme::c(theme::C_SURFACE)
    };

    let stats_text = format!(
        "{} · {}",
        plural_tracks(card.track_count),
        format_total_duration(card.total_duration_sec),
    );

    let play_icon = if is_active && is_playing { "↻" } else { "▶" };

    div()
        .id(SharedString::from(format!("style-card-{}", style_id.as_str())))
        .w_full()
        .h(px(136.))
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
        // Clean style title
        .child(
            div()
                .text_size(px(22.))
                .font_bold()
                .text_color(fg)
                .child(profile.title),
        )
        // Bottom: track count / duration + compact circular play button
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
