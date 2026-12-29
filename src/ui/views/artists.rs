//! Uniform Artists table and Artist Card detail view.

use super::library::{render_track_row, selection_bar, table_header};
use super::RootView;
use crate::ui::artists::split_artists;
use crate::ui::format::format_total_duration;
use crate::ui::state::{TrackClickScope, View};
use crate::ui::theme;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::v_virtual_list;
use gpui_kit::component::{h_flex, v_flex, Sizable as _, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::rc::Rc;

pub fn view(root: &RootView, cx: &mut Context<RootView>) -> impl IntoElement {
    let app = root.app.clone();
    let state = app.read(cx);

    let dim = theme::c(theme::C_TEXT_DIM);
    let text = theme::c(theme::C_TEXT);
    let border = theme::c(theme::C_BORDER);
    let bg = theme::c(theme::C_BG);
    let hover = theme::c(theme::C_SURFACE_HI);

    let needle = state.search.trim().to_lowercase();
    let artists: Vec<_> = state
        .artists
        .iter()
        .filter(|a| {
            needle.is_empty()
                || a.name.to_lowercase().contains(&needle)
                || a.genre.to_lowercase().contains(&needle)
        })
        .cloned()
        .collect();

    let item_sizes = Rc::new(vec![size(px(0.), px(42.)); artists.len()]);

    v_flex()
        .size_full()
        .bg(bg)
        .child(
            h_flex()
                .px_5()
                .pb_3()
                .justify_between()
                .items_center()
                .border_b_1()
                .border_color(border)
                .child(
                    h_flex()
                        .gap_3()
                        .items_baseline()
                        .child(
                            div()
                                .text_size(px(18.))
                                .font_bold()
                                .text_color(text)
                                .child("Артисты"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(dim)
                                .child(format!("{} артистов", artists.len())),
                        ),
                )
                .child(Input::new(&state.search_input).w(px(300.))),
        )
        .child(
            h_flex()
                .h(px(32.))
                .px_5()
                .gap_3()
                .text_xs()
                .text_color(dim)
                .border_b_1()
                .border_color(border)
                .child(div().w(px(32.)).child("#"))
                .child(div().flex_1().min_w_0().child("Артист"))
                .child(div().w(px(180.)).child("Жанр"))
                .child(div().w(px(90.)).text_right().child("Треки")),
        )
        .child(
            v_flex()
                .flex_grow_1()
                .min_h_0()
                .size_full()
                .relative()
                .overflow_hidden()
                .when(artists.is_empty(), |this| {
                    this.child(
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(dim)
                            .child("Артисты не найдены"),
                    )
                })
                .when(!artists.is_empty(), |this| {
                    let artists = Rc::new(artists);
                    this.child(
                        v_virtual_list(
                            cx.entity(),
                            "artists-list",
                            item_sizes,
                            move |_root, range: std::ops::Range<usize>, _window, _cx| {
                                let app = app.clone();
                                range
                                    .map(|index| {
                                        let Some(artist) = artists.get(index) else {
                                            return div().into_any_element();
                                        };
                                        let name = artist.name.clone();
                                        let track_count = artist.track_count;
                                        let genre = if artist.genre.is_empty() {
                                            "—".to_string()
                                        } else {
                                            artist.genre.clone()
                                        };
                                        let app = app.clone();

                                        h_flex()
                                            .id(format!("artist-{index}"))
                                            .w_full()
                                            .h(px(42.))
                                            .px_5()
                                            .gap_3()
                                            .items_center()
                                            .text_sm()
                                            .bg(bg)
                                            .border_b_1()
                                            .border_color(border.opacity(0.45))
                                            .cursor_pointer()
                                            .hover(move |style| style.bg(hover))
                                            .on_click(move |_, _, cx| {
                                                let target = name.clone();
                                                app.update(cx, |state, cx| {
                                                    state.open_artist(target);
                                                    cx.notify();
                                                });
                                            })
                                            .child(
                                                div()
                                                    .w(px(32.))
                                                    .font_family(theme::FONT_MONO)
                                                    .text_xs()
                                                    .text_color(dim)
                                                    .child(format!("{}", index + 1)),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .font_medium()
                                                    .text_color(text)
                                                    .child(artist.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .w(px(180.))
                                                    .truncate()
                                                    .text_xs()
                                                    .text_color(dim)
                                                    .child(genre),
                                            )
                                            .child(
                                                div()
                                                    .w(px(90.))
                                                    .text_right()
                                                    .font_family(theme::FONT_MONO)
                                                    .text_xs()
                                                    .text_color(dim)
                                                    .child(format!("{track_count}")),
                                            )
                                            .into_any_element()
                                    })
                                    .collect::<Vec<_>>()
                            },
                        )
                        .track_scroll(&root.artists_scroll_handle),
                    )
                    .child(Scrollbar::vertical(&root.artists_scroll_handle).viewport_from_layout())
                }),
        )
}

pub fn detail_view(root: &RootView, cx: &mut Context<RootView>) -> impl IntoElement {
    let app = root.app.clone();
    let state = app.read(cx);

    let artist_name = state
        .selected_artist
        .clone()
        .unwrap_or_else(|| "Артист".to_string());
    let dim = theme::c(theme::C_TEXT_DIM);
    let text = theme::c(theme::C_TEXT);
    let surface = theme::c(theme::C_SURFACE);
    let border = theme::c(theme::C_BORDER);
    let bg = theme::c(theme::C_BG);
    let hover = theme::c(theme::C_SURFACE_HI);
    let playing_path = state.playing_path.clone();
    let is_playing = state.playback.playing;
    let selected_tracks = state.selected_tracks.clone();
    let selected_count = selected_tracks.len();

    let artist_tracks: Vec<_> = state
        .tracks
        .iter()
        .filter(|t| {
            split_artists(&t.artist)
                .iter()
                .any(|a| a.eq_ignore_ascii_case(&artist_name))
        })
        .cloned()
        .collect();

    let total_sec: f64 = artist_tracks.iter().map(|t| t.duration_sec).sum();
    let genre = artist_tracks
        .iter()
        .find(|t| !t.genre.is_empty())
        .map(|t| t.genre.clone())
        .unwrap_or_else(|| "Не указан".to_string());
    let initial = artist_name
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();

    let preset = theme::gradient_preset(state.gradient_index);
    let avatar_fg = if preset.dark_fg {
        theme::c(theme::C_SURFACE)
    } else {
        theme::c(theme::C_TEXT)
    };

    let (app_back, app_play, app_wave) = (app.clone(), app.clone(), app.clone());
    let name_play = artist_name.clone();
    let name_wave = artist_name.clone();

    v_flex()
        .size_full()
        .bg(bg)
        .child(
            v_flex()
                .px_5()
                .pb_4()
                .gap_3()
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .id("artist-back")
                                .w(px(140.))
                                .text_xs()
                                .text_color(dim)
                                .cursor_pointer()
                                .hover(move |s| s.text_color(text))
                                .on_click(move |_, _, cx| {
                                    app_back.update(cx, |state, cx| {
                                        state.selected_artist = None;
                                        state.set_view(View::Artists);
                                        cx.notify();
                                    });
                                })
                                .child("← Все артисты"),
                        )
                        .when(selected_count > 0, |this| {
                            this.child(selection_bar(app.clone(), selected_count, false))
                        }),
                )
                .child(
                    h_flex()
                        .w_full()
                        .p_5()
                        .gap_4()
                        .rounded_2xl()
                        .bg(surface)
                        .border_1()
                        .border_color(border)
                        .items_center()
                        .child(
                            div()
                                .w(px(72.))
                                .h(px(72.))
                                .rounded_full()
                                .flex_shrink_0()
                                .bg(linear_gradient(
                                    preset.angle,
                                    linear_color_stop(theme::c(preset.from), 0.0),
                                    linear_color_stop(theme::c(preset.to), 1.0),
                                ))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(28.))
                                .font_bold()
                                .text_color(avatar_fg)
                                .child(initial),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div()
                                        .text_size(px(24.))
                                        .font_bold()
                                        .truncate()
                                        .text_color(text)
                                        .child(artist_name.clone()),
                                )
                                .child(div().text_xs().text_color(dim).child(format!(
                                    "{} · {} треков · {}",
                                    genre,
                                    artist_tracks.len(),
                                    format_total_duration(total_sec)
                                ))),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    Button::new("artist-play")
                                        .small()
                                        .primary()
                                        .label("Слушать")
                                        .on_click(move |_, _, cx| {
                                            let target = name_play.clone();
                                            app_play.update(cx, |state, cx| {
                                                state.play_artist(&target, false);
                                                cx.notify();
                                            });
                                        }),
                                )
                                .child(
                                    Button::new("artist-shuffle")
                                        .small()
                                        .label("Вперемешку")
                                        .on_click(move |_, _, cx| {
                                            let target = name_wave.clone();
                                            app_wave.update(cx, |state, cx| {
                                                state.play_artist(&target, true);
                                                cx.notify();
                                            });
                                        }),
                                ),
                        ),
                ),
        )
        .child(table_header(dim, border))
        .child(
            v_flex()
                .id("artist-tracks-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(artist_tracks.iter().enumerate().map(|(index, track)| {
                    let is_selected = selected_tracks.contains(&track.file_path);
                    render_track_row(
                        index,
                        track,
                        playing_path.as_deref(),
                        is_playing,
                        is_selected,
                        TrackClickScope::Artist(artist_name.clone()),
                        None,
                        app.clone(),
                        bg,
                        hover,
                        border,
                    )
                })),
        )
}
