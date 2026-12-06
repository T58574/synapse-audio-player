//! Style Mix Cards view: curated DJ-mixed stations generated from the user's local library.

use super::RootView;
use crate::mix::StyleCard;
use crate::ui::format::format_total_duration;
use crate::ui::theme;

use gpui_kit::component::{h_flex, v_flex, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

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
                                            "{} стилей · {} треков",
                                            cards.len(),
                                            total_tracks
                                        )),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(dim)
                                .child("Выбери стиль — треки подберутся по гармонии и BPM и сведутся автоматически"),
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
                .when(cards.is_empty(), |this| {
                    this.child(
                        div()
                            .size_full()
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
                            .flex()
                            .flex_wrap()
                            .gap_4()
                            .children(cards.into_iter().map(|card| {
                                let is_active = active_style == Some(card.profile.id);
                                render_style_card(card, is_active, is_playing, app.clone())
                            })),
                    )
                }),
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
        "{} треков · ~{} BPM · {}",
        card.track_count,
        card.avg_bpm as i64,
        format_total_duration(card.total_duration_sec),
    );

    let action_label = if is_active && is_playing {
        "↻ Обновить сет"
    } else {
        "▶ Запустить микс"
    };

    div()
        .id(SharedString::from(format!("style-card-{}", style_id.as_str())))
        .min_w(px(270.))
        .flex_1()
        .h(px(196.))
        .rounded_2xl()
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
        // Bottom: stats + launch pill
        .child(
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::FONT_MONO)
                        .text_color(fg_dim)
                        .child(stats_text),
                )
                .child(
                    div()
                        .px_3()
                        .py_1p5()
                        .rounded_full()
                        .bg(btn_bg)
                        .text_xs()
                        .font_bold()
                        .text_color(btn_fg)
                        .child(action_label),
                ),
        )
}
