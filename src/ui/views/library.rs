//! Sidebar navigation card and uniform track table (with clickable artist links).

use super::RootView;
use crate::library::TrackRecord;
use crate::ui::artists::split_artists;
use crate::ui::state::{AppState, View};
use crate::ui::theme;

use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::v_virtual_list;
use gpui_kit::component::{h_flex, v_flex, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;
use std::rc::Rc;

pub fn sidebar(root: &RootView, cx: &mut Context<RootView>) -> impl IntoElement {
    let app = root.app.clone();
    let state = app.read(cx);
    let view = state.view;
    let show_search = state.show_search;
    let selected = state.selected_playlist.clone();
    let playlists = state.playlists.clone();

    let dim = theme::c(theme::C_TEXT_DIM);
    let text = theme::c(theme::C_TEXT);
    let surface = theme::c(theme::C_SURFACE);
    let hover = theme::c(theme::C_SURFACE_HI);

    v_flex()
        .w_full()
        .rounded_2xl()
        .bg(surface)
        .p_4()
        .gap_1()
        .child(nav_item(
            "nav-tracks",
            "Треки",
            view == View::Library && selected.is_none() && !show_search,
            text,
            dim,
            hover,
            {
                let app = app.clone();
                move |_, cx| {
                    app.update(cx, |state, cx| {
                        state.show_search = false;
                        state.open_tracks();
                        cx.notify();
                    });
                }
            },
        ))
        .child(nav_item(
            "nav-search",
            "Поиск",
            show_search,
            text,
            dim,
            hover,
            {
                let app = app.clone();
                move |window, cx| {
                    let search_input = app.read(cx).search_input.clone();
                    app.update(cx, |state, cx| {
                        state.toggle_search();
                        if state.show_search && (state.view == View::Settings || state.view == View::ArtistDetail) {
                            state.set_view(View::Library);
                        }
                        cx.notify();
                    });
                    if app.read(cx).show_search {
                        search_input.update(cx, |input, cx| {
                            input.focus(window, cx);
                        });
                    }
                }
            },
        ))
        .child(nav_item(
            "nav-wave",
            "Моя волна",
            view == View::Wave,
            text,
            dim,
            hover,
            {
                let app = app.clone();
                move |_, cx| {
                    app.update(cx, |state, cx| {
                        state.show_search = false;
                        state.open_wave();
                        cx.notify();
                    });
                }
            },
        ))
        .child(nav_item(
            "nav-mixes",
            "DJ Миксы",
            view == View::Mixes,
            text,
            dim,
            hover,
            {
                let app = app.clone();
                move |_, cx| {
                    app.update(cx, |state, cx| {
                        state.show_search = false;
                        state.selected_playlist = None;
                        state.set_view(View::Mixes);
                        cx.notify();
                    });
                }
            },
        ))
        .child(nav_item(
            "nav-artists",
            "Артисты",
            view == View::Artists || view == View::ArtistDetail,
            text,
            dim,
            hover,
            {
                let app = app.clone();
                move |_, cx| {
                    app.update(cx, |state, cx| {
                        state.show_search = false;
                        state.selected_playlist = None;
                        state.set_view(View::Artists);
                        cx.notify();
                    });
                }
            },
        ))
        .when(!playlists.is_empty(), |this| {
            this.child(div().h(px(1.)).my_2().bg(theme::c(theme::C_BORDER)))
                .children(playlists.into_iter().map(|playlist| {
                    let active = selected.as_deref() == Some(playlist.name.as_str());
                    let name = playlist.name.clone();
                    let pl_id = playlist.id;
                    let app = app.clone();
                    nav_item(
                        format!("pl-{pl_id}"),
                        playlist.name,
                        active,
                        text,
                        dim,
                        hover,
                        move |_, cx| {
                            let name = name.clone();
                            app.update(cx, |state, cx| {
                                state.select_playlist(Some(name));
                                state.set_view(View::Library);
                                cx.notify();
                            });
                        },
                    )
                    .into_any_element()
                }))
        })
}

fn nav_item(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    text: Hsla,
    dim: Hsla,
    hover: Hsla,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w_full()
        .px_3()
        .py_2()
        .rounded_lg()
        .text_size(px(16.))
        .cursor_pointer()
        .text_color(if active { text } else { dim })
        .when(active, |this| this.font_semibold().bg(hover))
        .when(!active, |this| this.hover(move |s| s.bg(hover).text_color(text)))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label.into())
}

pub fn view(root: &RootView, cx: &mut Context<RootView>) -> impl IntoElement {
    let app = root.app.clone();
    let state = app.read(cx);

    let show_search = state.show_search || !state.search.is_empty();
    let summary = state.summary().to_string();
    let selected = state.selected_playlist.clone();
    let is_wave = state.view == View::Wave;
    let dim = theme::c(theme::C_TEXT_DIM);
    let border = theme::c(theme::C_BORDER);
    let bg = theme::c(theme::C_BG);
    let hover = theme::c(theme::C_SURFACE_HI);
    let playing_path = state.playing_path.clone();
    let item_sizes = Rc::new(vec![size(px(0.), px(38.)); state.filtered.len()]);

    let heading = if is_wave {
        "Моя волна".to_string()
    } else {
        selected.clone().unwrap_or_else(|| "Треки".to_string())
    };

    v_flex()
        .size_full()
        .bg(bg)
        .when(show_search || is_wave || selected.is_some() || !state.status.is_empty(), |this| {
            this.child(
                v_flex()
                    .px_5()
                    .pb_3()
                    .gap_2()
                    .border_b_1()
                    .border_color(border)
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap_4()
                            .child(
                                h_flex()
                                    .gap_3()
                                    .items_baseline()
                                    .child(
                                        div()
                                            .text_size(px(18.))
                                            .font_bold()
                                            .text_color(theme::c(theme::C_TEXT))
                                            .child(heading),
                                    )
                                    .child(div().text_xs().text_color(dim).child(summary)),
                            )
                            .when(show_search, |this| {
                                this.child(Input::new(&state.search_input).w(px(300.)))
                            }),
                    )
                    .when(!state.status.is_empty(), |this| {
                        this.child(div().text_xs().text_color(dim).child(state.status.clone()))
                    }),
            )
        })
        .child(table_header(dim, border))
        .child(
            v_flex()
                .flex_grow_1()
                .min_h_0()
                .size_full()
                .relative()
                .overflow_hidden()
                .when(state.filtered.is_empty(), |this| {
                    this.child(
                        div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(dim)
                            .child("Нет треков · выберите папку в Настройках"),
                    )
                })
                .when(!state.filtered.is_empty(), |this| {
                    this.child(
                        v_virtual_list(
                            cx.entity(),
                            "track-list",
                            item_sizes,
                            move |root, range: std::ops::Range<usize>, _window, cx| {
                                let state = root.app.read(cx);
                                range
                                    .map(|index| {
                                        let Some(&track_index) = state.filtered.get(index) else {
                                            return div().into_any_element();
                                        };
                                        let track = &state.tracks[track_index];
                                        render_track_row(
                                            index,
                                            track,
                                            playing_path.as_deref(),
                                            state.playback.playing,
                                            root.app.clone(),
                                            bg,
                                            hover,
                                            border,
                                        )
                                    })
                                    .collect::<Vec<_>>()
                            },
                        )
                        .track_scroll(&root.track_scroll_handle),
                    )
                    .child(Scrollbar::vertical(&root.track_scroll_handle).viewport_from_layout())
                }),
        )
}

pub fn table_header(dim: Hsla, border: Hsla) -> impl IntoElement {
    h_flex()
        .h(px(32.))
        .px_5()
        .gap_3()
        .text_xs()
        .text_color(dim)
        .border_b_1()
        .border_color(border)
        .child(div().w(px(32.)).child("#"))
        .child(div().flex_1().min_w_0().child("Название"))
        .child(div().w(px(220.)).child("Артист"))
        .child(div().w(px(52.)).text_right().child("BPM"))
        .child(div().w(px(48.)).text_right().child("Тон"))
        .child(div().w(px(56.)).text_right().child("Время"))
}

#[allow(clippy::too_many_arguments)]
pub fn render_track_row(
    index: usize,
    track: &TrackRecord,
    playing_path: Option<&str>,
    is_playing: bool,
    app: Entity<AppState>,
    bg: Hsla,
    hover: Hsla,
    border: Hsla,
) -> AnyElement {
    let is_current = playing_path == Some(track.file_path.as_str());
    let is_playing_this = is_current && is_playing;
    let path = track.file_path.clone();
    let text = theme::c(theme::C_TEXT);
    let muted = theme::c(theme::C_TEXT_DIM);
    let artists = split_artists(&track.artist);

    h_flex()
        .id(format!("track-{index}"))
        .w_full()
        .h(px(38.))
        .px_5()
        .gap_3()
        .items_center()
        .text_sm()
        .bg(if is_current { hover } else { bg })
        .border_b_1()
        .border_color(border.opacity(0.45))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .on_click({
            let app = app.clone();
            move |_, _, cx| {
                app.update(cx, |state, cx| {
                    state.play_path(&path);
                    cx.notify();
                });
            }
        })
        .child(
            div()
                .w(px(32.))
                .font_family(theme::FONT_MONO)
                .text_xs()
                .text_color(if is_current { text } else { muted })
                .child(if is_current {
                    if is_playing_this {
                        "▶".to_string()
                    } else {
                        "⏸".to_string()
                    }
                } else {
                    format!("{}", index + 1)
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .when(is_current, |this| this.font_semibold())
                .text_color(text)
                .child(track.title.clone()),
        )
        .child(
            h_flex()
                .w(px(220.))
                .min_w_0()
                .overflow_hidden()
                .text_xs()
                .text_color(muted)
                .children(artists.into_iter().enumerate().map(|(a_idx, artist_name)| {
                    let app = app.clone();
                    let target = artist_name.clone();
                    let label = if a_idx == 0 {
                        artist_name
                    } else {
                        format!(", {artist_name}")
                    };
                    div()
                        .id(format!("row-{index}-artist-{a_idx}"))
                        .cursor_pointer()
                        .hover(move |s| s.text_color(text).underline())
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            let name = target.clone();
                            app.update(cx, |state, cx| {
                                state.open_artist(name);
                                cx.notify();
                            });
                        })
                        .child(label)
                })),
        )
        .child(
            div()
                .w(px(52.))
                .text_right()
                .font_family(theme::FONT_MONO)
                .text_xs()
                .text_color(muted)
                .child(if track.bpm > 0.0 {
                    format!("{}", track.bpm.round() as i64)
                } else {
                    "—".to_string()
                }),
        )
        .child(
            div()
                .w(px(48.))
                .text_right()
                .font_family(theme::FONT_MONO)
                .text_xs()
                .text_color(muted)
                .child(if track.key_signature.is_empty() {
                    "—".to_string()
                } else {
                    track.key_signature.clone()
                }),
        )
        .child(
            div()
                .w(px(56.))
                .text_right()
                .font_family(theme::FONT_MONO)
                .text_xs()
                .text_color(muted)
                .child(crate::ui::format::format_duration(track.duration_sec)),
        )
        .into_any_element()
}
