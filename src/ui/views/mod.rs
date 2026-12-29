//! Root view, header chrome, layout shell and shared widget helpers.

pub mod artists;
pub mod equalizer;
pub mod library;
pub mod mixes;
pub mod player;
pub mod settings;

use super::state::{AppState, View};
use super::theme;

use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::VirtualListScrollHandle;
use gpui_kit::component::{h_flex, v_flex, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

pub struct Sliders {
    pub seek: Entity<SliderState>,
    pub volume: Entity<SliderState>,
    pub crossfade: Entity<SliderState>,
    pub eq: Vec<Entity<SliderState>>,
    pub dsp: Vec<Entity<SliderState>>,
}

pub const DSP_KEYS: [&str; 5] = ["limiter", "width", "reverb", "bass", "treble"];
pub const DSP_LABELS: [&str; 5] = ["Limiter", "Stereo width", "Reverb", "Bass boost", "Treble"];
pub const EQ_LABELS: [&str; 10] = [
    "40", "80", "160", "250", "500", "1k", "2k", "4k", "8k", "16k",
];
pub const EQ_RANGE: f32 = 12.0;

fn slider(min: f32, max: f32, step: f32, value: f32) -> SliderState {
    SliderState::new().min(min).max(max).step(step).default_value(value)
}

#[derive(Default)]
pub struct PendingSync {
    seek: Option<f32>,
    volume: Option<f32>,
    crossfade: Option<f32>,
}

#[derive(Default)]
pub struct Dragging {
    seek: bool,
    volume: bool,
    crossfade: bool,
}

pub struct RootView {
    pub app: Entity<AppState>,
    pub focus_handle: FocusHandle,
    pub sliders: Sliders,
    pub pending: PendingSync,
    pub dragging: Dragging,
    pub track_scroll_handle: VirtualListScrollHandle,
    pub artists_scroll_handle: VirtualListScrollHandle,
}

impl RootView {
    pub fn new(app: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let initial_volume = app.read(cx).volume;
        let initial_crossfade = app.read(cx).crossfade as f32;

        let seek = cx.new(|_| slider(0.0, 1.0, 0.001, 0.0));
        let volume = cx.new(|_| slider(0.0, 1.0, 0.01, initial_volume));
        let crossfade = cx.new(|_| slider(1.0, 12.0, 0.5, initial_crossfade));
        let eq: Vec<Entity<SliderState>> = (0..10)
            .map(|_| cx.new(|_| slider(-EQ_RANGE, EQ_RANGE, 0.5, 0.0)))
            .collect();
        let dsp: Vec<Entity<SliderState>> = DSP_KEYS
            .iter()
            .map(|key| {
                let (min, max, step, default) = match *key {
                    "limiter" => (0.0, 1.0, 0.05, 0.0),
                    "width" => (0.5, 2.0, 0.05, 1.0),
                    "reverb" => (0.0, 1.0, 0.05, 0.0),
                    "bass" => (0.0, 1.0, 0.05, 0.0),
                    "treble" => (0.0, 1.0, 0.05, 0.0),
                    _ => (0.0, 1.0, 0.05, 0.0),
                };
                cx.new(|_| slider(min, max, step, default))
            })
            .collect();

        cx.subscribe(&seek, |this: &mut Self, _, event: &SliderEvent, cx| {
            match event {
                // While the user drags, playback ticks must not stomp the thumb.
                SliderEvent::Change(_) => this.dragging.seek = true,
                SliderEvent::Release(value) => {
                    this.dragging.seek = false;
                    let fraction = value.start() as f64;
                    this.app.update(cx, |state, cx| {
                        let seconds = fraction * state.playback.duration;
                        state.seek(seconds);
                        cx.notify();
                    });
                }
            }
        })
        .detach();

        cx.subscribe(
            &volume,
            |this: &mut Self, _, event: &SliderEvent, cx| match event {
                SliderEvent::Change(value) => {
                    this.dragging.volume = true;
                    let value = value.start();
                    this.app.update(cx, |state, cx| {
                        state.set_volume(value);
                        cx.notify();
                    });
                }
                SliderEvent::Release(_) => {
                    this.dragging.volume = false;
                    this.app.update(cx, |state, _| state.persist_volume());
                }
            },
        )
        .detach();

        cx.subscribe(
            &crossfade,
            |this: &mut Self, _, event: &SliderEvent, cx| match event {
                SliderEvent::Change(_) => this.dragging.crossfade = true,
                SliderEvent::Release(value) => {
                    this.dragging.crossfade = false;
                    let value = value.start() as f64;
                    this.app.update(cx, |state, cx| {
                        state.set_crossfade(value);
                        cx.notify();
                    });
                }
            },
        )
        .detach();

        for (band, state) in eq.iter().enumerate() {
            cx.subscribe(state, move |this: &mut Self, _, event: &SliderEvent, cx| {
                if let SliderEvent::Change(value) = event {
                    let value = value.start();
                    this.app.update(cx, |state, cx| {
                        state.set_eq_band(band, value);
                        cx.notify();
                    });
                }
            })
            .detach();
        }

        for (index, state) in dsp.iter().enumerate() {
            cx.subscribe(state, move |this: &mut Self, _, event: &SliderEvent, cx| {
                if let SliderEvent::Change(value) = event {
                    let value = value.start();
                    this.app.update(cx, |state, cx| {
                        state.set_dsp_param(DSP_KEYS[index], value);
                        cx.notify();
                    });
                }
            })
            .detach();
        }

        cx.observe(&app, |this, _, cx| {
            let (position, duration, volume, crossfade) = {
                let state = this.app.read(cx);
                (
                    state.playback.position,
                    state.playback.duration,
                    state.volume,
                    state.crossfade,
                )
            };
            let fraction = if duration > 0.0 {
                (position / duration).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            if !this.dragging.seek
                && (this.sliders.seek.read(cx).value().start() - fraction).abs() > 0.002
            {
                this.pending.seek = Some(fraction);
            }
            if !this.dragging.volume
                && (this.sliders.volume.read(cx).value().start() - volume).abs() > 0.005
            {
                this.pending.volume = Some(volume);
            }
            if !this.dragging.crossfade
                && (this.sliders.crossfade.read(cx).value().start() - crossfade as f32).abs() > 0.01
            {
                this.pending.crossfade = Some(crossfade as f32);
            }
            cx.notify();
        })
        .detach();

        Self {
            app,
            focus_handle,
            pending: PendingSync::default(),
            dragging: Dragging::default(),
            sliders: Sliders {
                seek,
                volume,
                crossfade,
                eq,
                dsp,
            },
            track_scroll_handle: VirtualListScrollHandle::new(),
            artists_scroll_handle: VirtualListScrollHandle::new(),
        }
    }

    fn sync_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(value) = self.pending.seek.take() {
            let slider = self.sliders.seek.clone();
            slider.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        if let Some(value) = self.pending.volume.take() {
            let slider = self.sliders.volume.clone();
            slider.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        if let Some(value) = self.pending.crossfade.take() {
            let slider = self.sliders.crossfade.clone();
            slider.update(cx, |state, cx| state.set_value(value, window, cx));
        }
    }

    pub fn reset_sliders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for slider in &self.sliders.eq {
            slider.update(cx, |state, cx| state.set_value(0.0, window, cx));
        }
        self.app.update(cx, |state, cx| {
            state.reset_eq();
            cx.notify();
        });
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.app.clone();
        let state = app.read(cx);
        let view = state.view;
        let show_eq = state.show_equalizer;
        let playing = state.playback.playing;
        let visualizer = state.visualizer;
        let spectrum = state.spectrum;
        let preset = theme::gradient_preset(state.gradient_index);

        let text = theme::c(theme::C_TEXT);
        let dim = theme::c(theme::C_TEXT_DIM);
        let surface = theme::c(theme::C_SURFACE);
        let hover = theme::c(theme::C_SURFACE_HI);
        let bar_active_a = theme::c(preset.from);
        let bar_active_b = theme::c(preset.to);

        let (app_home, app_eq, app_settings) = (app.clone(), app.clone(), app.clone());

        h_flex()
            .h(px(64.))
            .px_6()
            .gap_4()
            .justify_between()
            .items_center()
            .bg(theme::c(theme::C_BG))
            .child(
                div()
                    .id("brand-logo")
                    .text_size(px(24.))
                    .font_bold()
                    .text_color(text)
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        app_home.update(cx, |state, cx| {
                            state.open_tracks();
                            cx.notify();
                        });
                    })
                    .child("SYNAPSE"),
            )
            .child(
                h_flex()
                    .flex_1()
                    .justify_center()
                    .items_center()
                    .h(px(28.))
                    .gap(px(2.5))
                    .when(visualizer, |this| {
                        this.children((0..super::state::SPECTRUM_BANDS).map(|i| {
                            let level = if playing { spectrum[i] } else { 0.0 };
                            let bar_color = if level > 0.01 {
                                if i % 2 == 0 {
                                    bar_active_a
                                } else {
                                    bar_active_b
                                }
                            } else {
                                dim.opacity(0.22)
                            };
                            div()
                                .w(px(2.5))
                                .h(px(24.0 * level.max(0.06)))
                                .rounded_full()
                                .bg(bar_color)
                        }))
                    }),
            )
            .child(
                h_flex()
                    .px_3()
                    .py_1p5()
                    .gap_2()
                    .rounded_xl()
                    .bg(surface)
                    .items_center()
                    .child(header_pill_btn(
                        "hdr-eq",
                        "Эквалайзер",
                        show_eq,
                        text,
                        dim,
                        hover,
                        move |cx| {
                            app_eq.update(cx, |state, cx| {
                                state.toggle_equalizer();
                                cx.notify();
                            });
                        },
                    ))
                    .child(header_pill_btn(
                        "hdr-settings",
                        "Настройки",
                        view == View::Settings,
                        text,
                        dim,
                        hover,
                        move |cx| {
                            app_settings.update(cx, |state, cx| {
                                if state.view == View::Settings {
                                    state.set_view(View::Library);
                                } else {
                                    state.set_view(View::Settings);
                                }
                                cx.notify();
                            });
                        },
                    )),
            )
    }

    fn body(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (view, show_eq, show_queue) = {
            let state = self.app.read(cx);
            (state.view, state.show_equalizer, state.show_queue)
        };

        let content = match view {
            View::Library | View::Wave => library::view(self, cx).into_any_element(),
            View::Mixes => mixes::view(self, cx).into_any_element(),
            View::Artists => artists::view(self, cx).into_any_element(),
            View::ArtistDetail => artists::detail_view(self, cx).into_any_element(),
            View::Settings => settings::view(self, cx).into_any_element(),
        };

        h_flex()
            .flex_1()
            .min_h_0()
            .px_6()
            .pb_5()
            .gap_5()
            .items_stretch()
            .child(
                v_flex()
                    .w(px(280.))
                    .h_full()
                    .flex_shrink_0()
                    .gap_4()
                    .child(library::sidebar(self, cx))
                    .child(player::view(self, cx)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .rounded_2xl()
                    .overflow_hidden()
                    .child(content),
            )
            .when(show_eq, |this| this.child(equalizer::view(self, cx)))
            .when(show_queue, |this| this.child(player::queue_panel(self, cx)))
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let has_modal = self.app.read(cx).pending_delete.is_some();
        if has_modal {
            if event.keystroke.key == "escape" {
                self.app.update(cx, |state, cx| {
                    state.cancel_pending_delete();
                    cx.notify();
                });
            }
            return;
        }

        let search_focused = {
            let state = self.app.read(cx);
            state.search_input.read(cx).focus_handle(cx).is_focused(window)
        };
        if search_focused {
            if event.keystroke.key == "escape" {
                self.app.update(cx, |state, cx| {
                    state.set_search(String::new());
                    state.search_input.update(cx, |input, cx| {
                        input.set_value(String::new(), window, cx);
                    });
                    cx.notify();
                });
                window.focus(&self.focus_handle, cx);
            }
            return;
        }

        match event.keystroke.key.as_str() {
            "delete" | "backspace" => {
                self.app.update(cx, |state, cx| {
                    if matches!(state.view, View::Library | View::Wave | View::ArtistDetail)
                        && !state.selected_tracks.is_empty()
                    {
                        state.request_delete_selected();
                        cx.notify();
                    }
                });
            }
            "space" => {
                self.app.update(cx, |state, cx| {
                    state.toggle_play();
                    cx.notify();
                });
            }
            "left" => {
                self.app.update(cx, |state, cx| {
                    let new_pos = (state.playback.position - 5.0).max(0.0);
                    state.seek(new_pos);
                    cx.notify();
                });
            }
            "right" => {
                self.app.update(cx, |state, cx| {
                    let new_pos = (state.playback.position + 5.0).min(state.playback.duration);
                    state.seek(new_pos);
                    cx.notify();
                });
            }
            "up" => {
                self.app.update(cx, |state, cx| {
                    let new_vol = (state.volume + 0.05).min(1.0);
                    state.set_volume(new_vol);
                    state.persist_volume();
                    cx.notify();
                });
            }
            "down" => {
                self.app.update(cx, |state, cx| {
                    let new_vol = (state.volume - 0.05).max(0.0);
                    state.set_volume(new_vol);
                    state.persist_volume();
                    cx.notify();
                });
            }
            "m" => {
                self.app.update(cx, |state, cx| {
                    if state.volume > 0.0 {
                        state.set_volume(0.0);
                    } else {
                        state.set_volume(0.8);
                    }
                    state.persist_volume();
                    cx.notify();
                });
            }
            "n" | "j" => {
                self.app.update(cx, |state, cx| {
                    state.play_next();
                    cx.notify();
                });
            }
            "p" | "k" => {
                self.app.update(cx, |state, cx| {
                    state.play_prev();
                    cx.notify();
                });
            }
            "s" => {
                self.app.update(cx, |state, cx| {
                    state.toggle_shuffle();
                    cx.notify();
                });
            }
            "r" => {
                self.app.update(cx, |state, cx| {
                    state.toggle_repeat();
                    cx.notify();
                });
            }
            "q" => {
                self.app.update(cx, |state, cx| {
                    state.toggle_queue();
                    cx.notify();
                });
            }
            "e" => {
                self.app.update(cx, |state, cx| {
                    state.toggle_equalizer();
                    cx.notify();
                });
            }
            "escape" => {
                self.app.update(cx, |state, cx| {
                    if !state.selected_tracks.is_empty() {
                        state.clear_selection();
                    } else if state.show_equalizer {
                        state.show_equalizer = false;
                    } else if state.show_queue {
                        state.show_queue = false;
                    } else if state.view == View::ArtistDetail {
                        state.selected_artist = None;
                        state.set_view(View::Artists);
                    }
                    cx.notify();
                });
            }
            _ => {}
        }
    }
}

impl RootView {
    fn delete_confirm_modal(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pending = self.app.read(cx).pending_delete.clone()?;
        let app_cancel = self.app.clone();
        let app_backdrop = self.app.clone();
        let app_confirm = self.app.clone();

        let is_playlist = pending.playlist_name.is_some();
        let title = if is_playlist {
            "Убрать из плейлиста?".to_string()
        } else {
            "Удалить с диска?".to_string()
        };
        let description = if let Some(pl) = pending.playlist_name {
            format!("«{}» будет убран из плейлиста «{}». Файл на диске останется.", pending.display_label, pl)
        } else {
            format!(
                "«{}» будет удалён с диска и из кеша базы данных. Отменить это действие нельзя.",
                pending.display_label
            )
        };
        let confirm_label = if is_playlist {
            "Убрать"
        } else {
            "Удалить навсегда"
        };

        let surface = theme::c(theme::C_SURFACE);
        let surface_hi = theme::c(theme::C_SURFACE_HI);
        let border = theme::c(theme::C_BORDER);
        let text = theme::c(theme::C_TEXT);
        let dim = theme::c(theme::C_TEXT_DIM);
        let danger: Hsla = rgb(0xEF4444).into();

        Some(
            div()
                .id("delete-confirm-backdrop")
                .absolute()
                .inset_0()
                .bg(theme::c(0x000000).opacity(0.62))
                .flex()
                .items_center()
                .justify_center()
                .on_click(move |_, _, cx| {
                    app_backdrop.update(cx, |state, cx| {
                        state.cancel_pending_delete();
                        cx.notify();
                    });
                })
                .child(
                    v_flex()
                        .id("delete-confirm-dialog")
                        .w(px(400.))
                        .p_5()
                        .gap_4()
                        .rounded_2xl()
                        .bg(surface)
                        .border_1()
                        .border_color(border)
                        .on_click(|_, _, cx| {
                            cx.stop_propagation();
                        })
                        .child(
                            v_flex()
                                .gap_2()
                                .child(
                                    div()
                                        .text_base()
                                        .font_bold()
                                        .text_color(text)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(dim)
                                        .child(description),
                                ),
                        )
                        .child(
                            h_flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    div()
                                        .id("delete-cancel-btn")
                                        .px_3p5()
                                        .py_2()
                                        .rounded_lg()
                                        .text_sm()
                                        .cursor_pointer()
                                        .bg(surface_hi)
                                        .text_color(text)
                                        .hover(|s| s.opacity(0.88))
                                        .on_click(move |_, _, cx| {
                                            app_cancel.update(cx, |state, cx| {
                                                state.cancel_pending_delete();
                                                cx.notify();
                                            });
                                        })
                                        .child("Отмена"),
                                )
                                .child(
                                    div()
                                        .id("delete-confirm-btn")
                                        .px_3p5()
                                        .py_2()
                                        .rounded_lg()
                                        .text_sm()
                                        .font_semibold()
                                        .cursor_pointer()
                                        .bg(danger)
                                        .text_color(text)
                                        .hover(|s| s.opacity(0.88))
                                        .on_click(move |_, _, cx| {
                                            app_confirm.update(cx, |state, cx| {
                                                state.confirm_pending_delete();
                                                cx.notify();
                                            });
                                        })
                                        .child(confirm_label),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}

impl Render for RootView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_sliders(window, cx);
        let modal = self.delete_confirm_modal(cx);
        v_flex()
            .id("root-shell")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_key_down(event, window, cx);
            }))
            .relative()
            .size_full()
            .bg(theme::c(theme::C_BG))
            .text_color(theme::c(theme::C_TEXT))
            .child(self.header(cx))
            .child(self.body(cx))
            .when_some(modal, |this, modal| this.child(modal))
    }
}

fn header_pill_btn(
    id: &'static str,
    label: &'static str,
    active: bool,
    text: Hsla,
    dim: Hsla,
    hover: Hsla,
    on_click: impl Fn(&mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_2p5()
        .py_1()
        .rounded_lg()
        .text_xs()
        .cursor_pointer()
        .text_color(if active { text } else { dim })
        .when(active, |this| this.bg(hover).font_medium())
        .when(!active, |this| this.hover(move |s| s.bg(hover).text_color(text)))
        .on_click(move |_, _, cx| on_click(cx))
        .child(label)
}
