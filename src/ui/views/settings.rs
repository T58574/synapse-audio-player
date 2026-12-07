//! Settings: library folder, output device, crossfade and visualizer.

use super::RootView;
use crate::ui::format::format_total_duration;
use crate::ui::theme;

use gpui_kit::component::button::Button;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::{h_flex, v_flex, Sizable as _, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

pub fn view(root: &RootView, cx: &mut Context<RootView>) -> impl IntoElement {
    let app = root.app.clone();
    let state = app.read(cx);

    let text = theme::c(theme::C_TEXT);
    let dim = theme::c(theme::C_TEXT_DIM);
    let border = theme::c(theme::C_BORDER);
    let surface = theme::c(theme::C_SURFACE);

    v_flex()
        .id("settings-scroll")
        .size_full()
        .p_5()
        .gap_4()
        .bg(theme::c(theme::C_BG))
        .overflow_y_scroll()
        .child(
            div()
                .text_size(px(20.))
                .font_bold()
                .text_color(text)
                .child("Настройки"),
        )
        .child(
            card(surface, border)
                .child(section_title("БИБЛИОТЕКА МУЗЫКИ", dim))
                .child(div().text_sm().text_color(text).child(state.music_dir.clone()))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("settings-open")
                                .small()
                                .label("Выбрать папку")
                                .on_click({
                                    let app = app.clone();
                                    move |_, _, cx| {
                                        app.update(cx, |state, cx| {
                                            state.choose_folder();
                                            cx.notify();
                                        });
                                    }
                                }),
                        )
                        .child(
                            Button::new("settings-scan")
                                .small()
                                .label("Пересканировать")
                                .on_click({
                                    let app = app.clone();
                                    move |_, _, cx| {
                                        app.update(cx, |state, cx| {
                                            state.scan_directory(std::path::PathBuf::from(
                                                state.music_dir.clone(),
                                            ));
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                ),
        )
        .child(
            card(surface, border)
                .child(section_title("УСТРОЙСТВО ВЫВОДА", dim))
                .children(state.devices.clone().into_iter().map(|device| {
                    let app = app.clone();
                    Button::new(format!("device-{}", device.id))
                        .small()
                        .label(if device.is_default {
                            format!("{} (по умолчанию)", device.name)
                        } else {
                            device.name.clone()
                        })
                        .on_click(move |_, _, cx| {
                            let id = device.id.clone();
                            app.update(cx, |state, cx| {
                                state.set_device(id);
                                cx.notify();
                            });
                        })
                        .into_any_element()
                })),
        )
        .child(
            card(surface, border)
                .child(section_title("ВОСПРОИЗВЕДЕНИЕ", dim))
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(div().w(px(140.)).text_sm().text_color(text).child("Кроссфейд"))
                        .child(div().w(px(220.)).child(Slider::new(&root.sliders.crossfade)))
                        .child(
                            div()
                                .text_sm()
                                .text_color(dim)
                                .child(format!("{:.1} с", state.crossfade)),
                        ),
                )
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(div().w(px(140.)).text_sm().text_color(text).child("Визуализатор"))
                        .child(
                            Button::new("visualizer-toggle")
                                .small()
                                .label(if state.visualizer { "Вкл" } else { "Выкл" })
                                .on_click({
                                    let app = app.clone();
                                    move |_, _, cx| {
                                        app.update(cx, |state, cx| {
                                            state.toggle_visualizer();
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(div().w(px(140.)).text_sm().text_color(text).child("Волны микса"))
                        .child(
                            Button::new("mix-waves-toggle")
                                .small()
                                .label(if state.show_mix_waves { "Вкл" } else { "Выкл" })
                                .on_click({
                                    let app = app.clone();
                                    move |_, _, cx| {
                                        app.update(cx, |state, cx| {
                                            state.toggle_mix_waves();
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                )
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(div().w(px(140.)).text_sm().text_color(text).child("Автомикс"))
                        .child(
                            Button::new("automix-toggle")
                                .small()
                                .label(if state.automix { "Вкл" } else { "Выкл" })
                                .on_click({
                                    let app = app.clone();
                                    move |_, _, cx| {
                                        app.update(cx, |state, cx| {
                                            state.toggle_automix();
                                            cx.notify();
                                        });
                                    }
                                }),
                        ),
                ),
        )
        .child(
            card(surface, border)
                .child(section_title("СТАТИСТИКА", dim))
                .child(div().text_sm().text_color(dim).child(format!(
                    "{} треков · {} · {} артистов",
                    state.tracks.len(),
                    format_total_duration(state.tracks.iter().map(|t| t.duration_sec).sum()),
                    state.artists.len()
                ))),
        )
}

fn card(surface: Hsla, border: Hsla) -> Div {
    v_flex()
        .w_full()
        .gap_2()
        .p_4()
        .rounded_2xl()
        .bg(surface)
        .border_1()
        .border_color(border)
}

fn section_title(text: &'static str, dim: Hsla) -> impl IntoElement {
    div().text_xs().font_semibold().text_color(dim).child(text)
}
