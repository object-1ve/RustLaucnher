//! Frameless custom titlebar with brand logo, search/settings buttons and
//! Winc-style window controls.

use gpui::{
    ClickEvent, Context, Div, FontWeight, Stateful, Window, WindowControlArea, div, img,
    prelude::*, px, rgb,
};

use super::OopsLauncher;
use crate::theme::Theme;

#[derive(Clone, Copy)]
enum Glyph {
    Minimize,
    Maximize { restore: bool },
    Close,
    Search,
    Settings,
}

fn title_button(
    id: &'static str,
    glyph: Glyph,
    danger: bool,
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let glyph_color = if danger {
        theme.on_accent
    } else {
        theme.text
    };
    let hover_color = if danger {
        theme.on_accent
    } else {
        theme.text_bright
    };
    let mut button = div()
        .id(id)
        .occlude()
        .group(id)
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_color(rgb(theme.text_muted))
        .cursor_pointer()
        .on_click(on_click);
    if danger {
        button = button.hover(|style| style.bg(rgb(theme.danger)).text_color(rgb(theme.on_accent)));
    } else {
        button = button.hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)));
    }
    let icon: Div = match glyph {
        Glyph::Minimize => div()
            .w(px(10.))
            .h(px(1.25))
            .rounded(px(0.625))
            .bg(rgb(theme.text_muted))
            .group_hover(id, move |style| style.bg(rgb(hover_color))),
        Glyph::Maximize { restore: false } => div()
            .size(px(10.))
            .rounded(px(1.))
            .border_1()
            .border_color(rgb(theme.text_muted))
            .group_hover(id, move |style| style.border_color(rgb(hover_color))),
        Glyph::Maximize { restore: true } => div()
            .relative()
            .size(px(10.))
            .child(
                div()
                    .absolute()
                    .right_0()
                    .top_0()
                    .size(px(7.5))
                    .rounded(px(1.))
                    .border_1()
                    .border_color(rgb(theme.text_muted))
                    .group_hover(id, move |style| style.border_color(rgb(hover_color))),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .bottom_0()
                    .size(px(7.5))
                    .rounded(px(1.))
                    .border_1()
                    .border_color(rgb(theme.text_muted))
                    .group_hover(id, move |style| style.border_color(rgb(hover_color))),
            ),
        Glyph::Close => div()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(12.))
            .line_height(px(12.))
            .group_hover(id, move |style| style.text_color(rgb(hover_color)))
            .child("✕"),
        Glyph::Search => div()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(14.))
            .line_height(px(14.))
            .text_color(rgb(glyph_color))
            .group_hover(id, move |style| style.text_color(rgb(hover_color)))
            .child("⌕"),
        Glyph::Settings => div()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(15.))
            .line_height(px(15.))
            .text_color(rgb(glyph_color))
            .group_hover(id, move |style| style.text_color(rgb(hover_color)))
            .child("⚙"),
    };
    button.child(icon)
}

#[cfg(windows)]
fn toggle_maximize(window: &mut Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if !window.is_maximized() {
        window.zoom_window();
        return;
    }
    if let Ok(handle) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(win32) = handle.as_raw()
    {
        unsafe extern "system" {
            fn ShowWindowAsync(hwnd: *mut core::ffi::c_void, n_cmd_show: i32) -> i32;
        }
        const SW_RESTORE: i32 = 9;
        let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
        unsafe {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
    }
}

#[cfg(not(windows))]
fn toggle_maximize(window: &mut Window) {
    window.zoom_window();
}

impl OopsLauncher {
    pub(super) fn render_titlebar(&self, maximized: bool, cx: &mut Context<Self>) -> Div {
        let theme = self.theme();
        div()
            .flex_none()
            .h(px(40.))
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .bg(rgb(theme.frame))
            .border_b_1()
            .border_color(rgb(theme.border_soft))
            .window_control_area(WindowControlArea::Drag)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .pl(px(12.))
                    .flex_1()
                    .min_w(px(0.))
                    .child(img(self.logo.clone()).size(px(22.)))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text_bright))
                            .child("OopsLauncher"),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(rgb(theme.text_dim))
                            .child("原生启动器"),
                    )
                    .child(
                        div()
                            .ml(px(6.))
                            .flex_none()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(rgb(theme.card))
                            .border_1()
                            .border_color(rgb(theme.border_soft))
                            .text_size(px(10.))
                            .text_color(rgb(theme.text_dim))
                            .child("GPUI"),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.))
                    .pr(px(12.))
                    .child(
                        div().mr(px(5.)).child(title_button(
                            "titlebar-search",
                            Glyph::Search,
                            false,
                            theme,
                            cx.listener(|this, _, window, cx| this.open_search(window, cx)),
                        )),
                    )
                    .child(
                        div()
                            .relative()
                            .mr(px(5.))
                            .child(title_button(
                                "titlebar-settings",
                                Glyph::Settings,
                                false,
                                theme,
                                cx.listener(|this, _, _, cx| this.open_settings(cx)),
                            ))
                            .when(self.update_available(), |element| {
                                element.child(
                                    div()
                                        .absolute()
                                        .top(px(1.))
                                        .right(px(1.))
                                        .size(px(7.))
                                        .rounded_full()
                                        .bg(rgb(theme.accent))
                                        .border_1()
                                        .border_color(rgb(theme.frame)),
                                )
                            }),
                    )
                    .child(title_button(
                        "titlebar-min",
                        Glyph::Minimize,
                        false,
                        theme,
                        cx.listener(|_, _, window, _| window.minimize_window()),
                    ))
                    .child(title_button(
                        "titlebar-max",
                        Glyph::Maximize { restore: maximized },
                        false,
                        theme,
                        cx.listener(|_, _, window, _| toggle_maximize(window)),
                    ))
                    .child(title_button(
                        "titlebar-close",
                        Glyph::Close,
                        true,
                        theme,
                        cx.listener(|this, _, _, cx| this.request_close(cx)),
                    )),
            )
    }
}
