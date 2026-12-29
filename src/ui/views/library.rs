//! Sidebar navigation card and uniform track table (with clickable artist links).

use super::RootView;
use crate::library::TrackRecord;
use crate::ui::artists::split_artists;
use crate::ui::state::{AppState, SortColumn, SortDir, TrackClickScope, View};
use crate::ui::theme;

use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{h_flex, v_flex, Icon, StyledExt as _};
use gpui_kit::component::v_virtual_list;
use gpui_kit::prelude::*;
use gpui_kit::*;

pub fn sidebar(root: &RootView, cx: &mut Context<RootView>) -> impl IntoElement {
    let app = root.app.clone();
    let state = app.read(cx);
    let view = state.view;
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
            view == View::Library && selected.is_none(),
            text,
            dim,
            hover,
            {
                let app = app.clone();
                move |_, cx| {
                    app.update(cx, |state, cx| {
                        state.open_tracks();
                        cx.notify();
                    });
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

    let summary = state.summary().to_string();
    let selected = state.selected_playlist.clone();
    let selected_count = state.selected_tracks.len();
    let is_wave = state.view == View::Wave;
    let duplicates_only = state.duplicates_only;
    let sort_col = state.sort_column;
    let sort_dir = state.sort_dir;
    let dim = theme::c(theme::C_TEXT_DIM);
    let border = theme::c(theme::C_BORDER);
    let bg = theme::c(theme::C_BG);
    let hover = theme::c(theme::C_SURFACE_HI);
    let playing_path = state.playing_path.clone();
    let playlist_for_rows = if is_wave { None } else { selected.clone() };
    let item_sizes = state.track_item_sizes.clone();

    let heading = if is_wave {
        "Моя волна".to_string()
    } else {
        selected.clone().unwrap_or_else(|| "Треки".to_string())
    };

    v_flex()
        .size_full()
        .bg(bg)
        .child(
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
                        .child(
                            h_flex()
                                .gap_3()
                                .items_center()
                                .when(selected_count > 0, |this| {
                                    this.child(selection_bar(
                                        app.clone(),
                                        selected_count,
                                        !is_wave && selected.is_some(),
                                    ))
                                })
                                .when(!is_wave && selected.is_none(), |this| {
                                    let app_dupes = app.clone();
                                    let text = theme::c(theme::C_TEXT);
                                    let surface_hi = theme::c(theme::C_SURFACE_HI);
                                    this.child(
                                        div()
                                            .id("toggle-duplicates")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_lg()
                                            .text_xs()
                                            .cursor_pointer()
                                            .bg(if duplicates_only {
                                                surface_hi
                                            } else {
                                                theme::c(theme::C_SURFACE)
                                            })
                                            .text_color(if duplicates_only { text } else { dim })
                                            .hover(move |s| s.bg(surface_hi).text_color(text))
                                            .on_click(move |_, _, cx| {
                                                app_dupes.update(cx, |state, cx| {
                                                    state.toggle_duplicates();
                                                    cx.notify();
                                                });
                                            })
                                            .child("Дубли"),
                                    )
                                })
                                .child(Input::new(&state.search_input).w(px(240.))),
                        ),
                )
                .when(!state.status.is_empty(), |this| {
                    this.child(div().text_xs().text_color(dim).child(state.status.clone()))
                }),
        )
        .child(table_header_sortable(dim, border, app.clone(), sort_col, sort_dir))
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
                                        let is_selected =
                                            state.selected_tracks.contains(&track.file_path);
                                        render_track_row(
                                            index,
                                            track,
                                            playing_path.as_deref(),
                                            state.playback.playing,
                                            is_selected,
                                            TrackClickScope::Filtered,
                                            playlist_for_rows.clone(),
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

pub fn selection_bar(
    app: Entity<AppState>,
    selected_count: usize,
    in_playlist: bool,
) -> impl IntoElement {
    let text = theme::c(theme::C_TEXT);
    let dim = theme::c(theme::C_TEXT_DIM);
    let surface = theme::c(theme::C_SURFACE_HI);
    let danger: Hsla = rgb(0xEF4444).into();
    let app_del = app.clone();
    let app_clear = app;

    h_flex()
        .gap_2()
        .px_2p5()
        .py_1()
        .rounded_lg()
        .bg(surface)
        .items_center()
        .text_xs()
        .child(
            div()
                .text_color(text)
                .font_medium()
                .child(format!("Выбрано: {selected_count}")),
        )
        .child(
            div()
                .id("selection-delete")
                .px_2()
                .py_0p5()
                .rounded_md()
                .cursor_pointer()
                .text_color(danger)
                .hover(move |s| s.bg(danger.opacity(0.16)))
                .on_click(move |_, _, cx| {
                    app_del.update(cx, |state, cx| {
                        state.request_delete_selected();
                        cx.notify();
                    });
                })
                .child(if in_playlist {
                    "Убрать"
                } else {
                    "Удалить"
                }),
        )
        .child(
            div()
                .id("selection-clear")
                .px_1p5()
                .py_0p5()
                .rounded_md()
                .cursor_pointer()
                .text_color(dim)
                .hover(move |s| s.text_color(text))
                .on_click(move |_, _, cx| {
                    app_clear.update(cx, |state, cx| {
                        state.clear_selection();
                        cx.notify();
                    });
                })
                .child("×"),
        )
}

fn sort_label(base: &'static str, col: SortColumn, active: Option<SortColumn>, dir: SortDir) -> SharedString {
    if active == Some(col) {
        let arrow = if dir == SortDir::Asc { "▲" } else { "▼" };
        format!("{base} {arrow}").into()
    } else {
        base.into()
    }
}

pub fn table_header_sortable(
    dim: Hsla,
    border: Hsla,
    app: Entity<AppState>,
    active_col: Option<SortColumn>,
    dir: SortDir,
) -> impl IntoElement {
    let text = theme::c(theme::C_TEXT);
    let col_btn = |id: &'static str, col: SortColumn, label: &'static str, right: bool| {
        let app = app.clone();
        let is_active = active_col == Some(col);
        let el = div()
            .id(id)
            .cursor_pointer()
            .text_color(if is_active { text } else { dim })
            .hover(move |s| s.text_color(text))
            .on_click(move |_, _, cx| {
                app.update(cx, |state, cx| {
                    state.toggle_sort(col);
                    cx.notify();
                });
            })
            .child(sort_label(label, col, active_col, dir));
        if right { el.text_right() } else { el }
    };

    h_flex()
        .h(px(32.))
        .px_5()
        .gap_3()
        .text_xs()
        .text_color(dim)
        .border_b_1()
        .border_color(border)
        .child(div().w(px(32.)).child("#"))
        .child(col_btn("sort-title", SortColumn::Title, "Название", false).flex_1().min_w_0())
        .child(col_btn("sort-artist", SortColumn::Artist, "Артист", false).w(px(220.)))
        .child(col_btn("sort-bpm", SortColumn::Bpm, "BPM", true).w(px(52.)))
        .child(col_btn("sort-key", SortColumn::Key, "Тон", true).w(px(48.)))
        .child(col_btn("sort-dur", SortColumn::Duration, "Время", true).w(px(56.)))
        .child(div().w(px(32.)))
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
        .child(div().w(px(32.)))
}

#[allow(clippy::too_many_arguments)]
pub fn render_track_row(
    index: usize,
    track: &TrackRecord,
    playing_path: Option<&str>,
    is_playing: bool,
    is_selected: bool,
    scope: TrackClickScope,
    playlist_name: Option<String>,
    app: Entity<AppState>,
    bg: Hsla,
    hover: Hsla,
    border: Hsla,
) -> AnyElement {
    let is_current = playing_path == Some(track.file_path.as_str());
    let is_playing_this = is_current && is_playing;
    let path = track.file_path.clone();
    let delete_path = track.file_path.clone();
    let text = theme::c(theme::C_TEXT);
    let muted = theme::c(theme::C_TEXT_DIM);
    let danger: Hsla = rgb(0xEF4444).into();
    let selected_bg = text.opacity(0.10);
    let row_bg = if is_selected {
        selected_bg
    } else if is_current {
        hover
    } else {
        bg
    };
    let artists = split_artists(&track.artist);
    let app_del = app.clone();

    h_flex()
        .id(format!("track-{index}"))
        .w_full()
        .h(px(38.))
        .px_5()
        .gap_3()
        .items_center()
        .text_sm()
        .bg(row_bg)
        .border_b_1()
        .border_color(if is_selected {
            text.opacity(0.22)
        } else {
            border.opacity(0.45)
        })
        .cursor_pointer()
        .hover(move |style| {
            style.bg(if is_selected {
                text.opacity(0.14)
            } else {
                hover
            })
        })
        .on_click({
            let app = app.clone();
            move |event, _, cx| {
                let mods = event.modifiers();
                let shift = mods.shift;
                let secondary = mods.secondary(cx);
                let scope = scope.clone();
                let path = path.clone();
                app.update(cx, |state, cx| {
                    state.handle_track_click(&path, scope, shift, secondary);
                    cx.notify();
                });
            }
        })
        .child(
            div()
                .w(px(32.))
                .font_family(theme::FONT_MONO)
                .text_xs()
                .text_color(if is_current || is_selected {
                    text
                } else {
                    muted
                })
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
        .child(
            div()
                .w(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .id(format!("row-del-{index}"))
                        .w(px(26.))
                        .h(px(26.))
                        .rounded_md()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .text_color(muted.opacity(0.65))
                        .hover(move |s| s.bg(danger.opacity(0.16)).text_color(danger))
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            let path = delete_path.clone();
                            let pl = playlist_name.clone();
                            app_del.update(cx, |state, cx| {
                                state.request_delete_single(path, pl);
                                cx.notify();
                            });
                        })
                        .child(
                            Icon::new(gpui_kit::assets::IconName::Trash).size(px(14.)),
                        ),
                ),
        )
        .into_any_element()
}
