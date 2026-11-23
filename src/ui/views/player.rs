//! Bottom-left gradient player card and optional queue panel.

use super::RootView;
use crate::ui::artists::split_artists;
use crate::ui::format::format_duration;
use crate::ui::theme;

use gpui_kit::component::button::Button;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::Icon;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

pub fn view(root: &RootView, cx: &mut Context<RootView>) -> impl IntoElement {
    let app = root.app.clone();
    let state = app.read(cx);

    let title = if state.playback.title.is_empty() {
        "Нет трека".to_string()
    } else {
        state.playback.title.clone()
    };
    let raw_artist = state.playback.artist.clone();
    let bpm_text = if state.playback.bpm > 0.0 {
        format!("{} BPM", state.playback.bpm.round() as i64)
    } else {
        String::new()
    };
    let position = format_duration(state.playback.position);
    let duration = format_duration(state.playback.duration);
    let playing = state.playback.playing;
    let cover = state.playback.cover.clone();
    let preset = theme::gradient_preset(state.gradient_index);

    let fg = if preset.dark_fg {
        theme::c(theme::C_SURFACE)
    } else {
        theme::c(theme::C_TEXT)
    };
    let fg_dim = fg.opacity(0.75);
    let btn_bg = fg;
    let btn_fg = if preset.dark_fg {
        theme::c(theme::C_TEXT)
    } else {
        theme::c(theme::C_SURFACE)
    };
    let cover_bg = if preset.dark_fg {
        theme::c(theme::C_SURFACE).opacity(0.12)
    } else {
        theme::c(theme::C_TEXT).opacity(0.14)
    };

    let (app_play, app_prev, app_next) = (app.clone(), app.clone(), app.clone());
    let artists = split_artists(&raw_artist);

    v_flex()
        .w_full()
        .flex_1()
        .min_h(px(280.))
        .rounded_2xl()
        .p_5()
        .justify_between()
        .bg(linear_gradient(
            preset.angle,
            linear_color_stop(theme::c(preset.from), 0.0),
            linear_color_stop(theme::c(preset.to), 1.0),
        ))
        .text_color(fg)
        // Top: cover + title/artist + BPM
        .child(
            h_flex()
                .w_full()
                .gap_3()
                .items_start()
                .child(
                    div()
                        .w(px(64.))
                        .h(px(64.))
                        .flex_shrink_0()
                        .rounded_lg()
                        .bg(cover_bg)
                        .overflow_hidden()
                        .when_some(cover, |this, cover| {
                            this.child(
                                img(ImageSource::Image(cover))
                                    .w(px(64.))
                                    .h(px(64.))
                                    .rounded_lg(),
                            )
                        })
                        .when(state.playback.cover.is_none(), |this| {
                            this.flex()
                                .items_center()
                                .justify_center()
                                .text_lg()
                                .text_color(fg_dim)
                                .child("♪")
                        }),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .items_start()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(20.))
                                        .font_bold()
                                        .line_height(px(24.))
                                        .truncate()
                                        .text_color(fg)
                                        .child(title),
                                )
                                .when(!bpm_text.is_empty(), |this| {
                                    this.child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(fg_dim)
                                            .child(bpm_text),
                                    )
                                }),
                        )
                        .child(if artists.is_empty() {
                            div()
                                .text_xs()
                                .text_color(fg_dim)
                                .child("Выберите трек")
                                .into_any_element()
                        } else {
                            h_flex()
                                .flex_wrap()
                                .gap_x(px(4.))
                                .text_xs()
                                .text_color(fg_dim)
                                .children(artists.into_iter().enumerate().map(|(i, artist_name)| {
                                    let app = app.clone();
                                    let target = artist_name.clone();
                                    let label = if i == 0 {
                                        artist_name
                                    } else {
                                        format!(", {artist_name}")
                                    };
                                    div()
                                        .id(format!("player-artist-{i}"))
                                        .cursor_pointer()
                                        .hover(move |s| s.text_color(fg).underline())
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            let name = target.clone();
                                            app.update(cx, |state, cx| {
                                                state.open_artist(name);
                                                cx.notify();
                                            });
                                        })
                                        .child(label)
                                }))
                                .into_any_element()
                        }),
                ),
        )
        // Bottom: seek + transport + compact volume
        .child(
            v_flex()
                .w_full()
                .gap_3()
                .child(
                    v_flex()
                        .w_full()
                        .gap_1()
                        .child(
                            h_flex()
                                .w_full()
                                .justify_between()
                                .text_xs()
                                .text_color(fg_dim)
                                .child(position)
                                .child(duration),
                        )
                        .child(div().w_full().child(Slider::new(&root.sliders.seek))),
                )
                .child(
                    h_flex()
                        .w_full()
                        .justify_center()
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .id("player-prev")
                                .w(px(36.))
                                .h(px(36.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_color(fg)
                                .hover(move |s| s.bg(cover_bg))
                                .on_click(move |_, _, cx| {
                                    app_prev.update(cx, |state, cx| {
                                        state.play_prev();
                                        cx.notify();
                                    });
                                })
                                .child(Icon::new(gpui_kit::assets::IconName::SkipBack)),
                        )
                        .child(
                            div()
                                .id("player-play")
                                .w(px(50.))
                                .h(px(50.))
                                .rounded_full()
                                .bg(btn_bg)
                                .text_color(btn_fg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.88))
                                .on_click(move |_, _, cx| {
                                    app_play.update(cx, |state, cx| {
                                        state.toggle_play();
                                        cx.notify();
                                    });
                                })
                                .child(if playing {
                                    Icon::new(gpui_kit::assets::IconName::Pause)
                                } else {
                                    Icon::new(gpui_kit::assets::IconName::Play)
                                }),
                        )
                        .child(
                            div()
                                .id("player-next")
                                .w(px(36.))
                                .h(px(36.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_color(fg)
                                .hover(move |s| s.bg(cover_bg))
                                .on_click(move |_, _, cx| {
                                    app_next.update(cx, |state, cx| {
                                        state.play_next();
                                        cx.notify();
                                    });
                                })
                                .child(Icon::new(gpui_kit::assets::IconName::SkipForward)),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .items_center()
                        .child(div().text_xs().text_color(fg_dim).child("VOL"))
                        .child(div().flex_1().child(Slider::new(&root.sliders.volume))),
                ),
        )
}

pub fn queue_panel(root: &RootView, cx: &mut Context<RootView>) -> impl IntoElement {
    let app = root.app.clone();
    let state = app.read(cx);
    let queue: Vec<_> = state.player.queue.iter().cloned().collect();
    let dim = cx.theme().muted_foreground;

    v_flex()
        .w(px(280.))
        .h_full()
        .flex_shrink_0()
        .rounded_2xl()
        .border_1()
        .border_color(cx.theme().border)
        .bg(theme::c(theme::C_SURFACE))
        .child(
            h_flex()
                .px_4()
                .py_3()
                .justify_between()
                .items_center()
                .child(div().text_sm().font_semibold().child("Очередь"))
                .child(Button::new("clear-queue").small().label("Очистить").on_click({
                    let app = app.clone();
                    move |_, _, cx| {
                        app.update(cx, |state, cx| {
                            state.queue_clear();
                            cx.notify();
                        });
                    }
                })),
        )
        .child(
            v_flex()
                .id("queue-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(queue.into_iter().enumerate().map(|(index, track)| {
                    let app = app.clone();
                    h_flex()
                        .px_4()
                        .py_2()
                        .gap_2()
                        .items_center()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_sm().truncate().child(track.title.clone()))
                                .child(
                                    div()
                                        .text_xs()
                                        .truncate()
                                        .text_color(dim)
                                        .child(track.artist.clone()),
                                ),
                        )
                        .child(
                            Button::new(format!("queue-remove-{index}"))
                                .small()
                                .icon(Icon::new(gpui_kit::assets::IconName::X))
                                .on_click(move |_, _, cx| {
                                    app.update(cx, |state, cx| {
                                        state.queue_remove(index);
                                        cx.notify();
                                    });
                                }),
                        )
                        .into_any_element()
                })),
        )
}
