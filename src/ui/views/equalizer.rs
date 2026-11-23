//! Ten-band equalizer and DSP panel.

use super::RootView;
use crate::ui::theme;
use crate::ui::views::{DSP_LABELS, EQ_LABELS, EQ_RANGE};

use gpui_kit::component::button::Button;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::{h_flex, v_flex, Sizable as _, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;

pub fn view(root: &RootView, cx: &mut Context<RootView>) -> impl IntoElement {
    let app = root.app.clone();
    let state = app.read(cx);
    let dim = theme::c(theme::C_TEXT_DIM);
    let border = theme::c(theme::C_BORDER);

    v_flex()
        .w(px(300.))
        .h_full()
        .flex_shrink_0()
        .rounded_2xl()
        .border_1()
        .border_color(border)
        .bg(theme::c(theme::C_SURFACE))
        .p_4()
        .gap_3()
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(theme::c(theme::C_TEXT))
                        .child("Эквалайзер"),
                )
                .child(Button::new("eq-reset").small().label("Сброс").on_click({
                    let root = cx.entity();
                    move |_, window, cx| {
                        root.update(cx, |root, cx| root.reset_sliders(window, cx));
                    }
                })),
        )
        .child(
            h_flex().h(px(170.)).gap_1().items_end().children(
                EQ_LABELS
                    .iter()
                    .enumerate()
                    .map(|(band, label)| {
                        v_flex()
                            .flex_1()
                            .h_full()
                            .gap_1()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .h_full()
                                    .child(Slider::new(&root.sliders.eq[band]).vertical()),
                            )
                            .child(div().text_xs().text_color(dim).child(*label))
                    })
                    .collect::<Vec<_>>(),
            ),
        )
        .child(
            div()
                .text_xs()
                .text_color(dim)
                .child(format!("Диапазон ±{:.0} дБ", EQ_RANGE)),
        )
        .child(div().h(px(1.)).w_full().bg(border))
        .child(
            v_flex()
                .gap_2()
                .children(DSP_LABELS.iter().enumerate().map(|(index, label)| {
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().w(px(96.)).text_xs().text_color(dim).child(*label))
                        .child(div().flex_1().child(Slider::new(&root.sliders.dsp[index])))
                })),
        )
        .child(
            div()
                .text_xs()
                .text_color(dim)
                .child(format!("Громкость {:.0}%", state.volume * 100.0)),
        )
}
