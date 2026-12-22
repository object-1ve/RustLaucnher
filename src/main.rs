#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;
use oops_launcher::app::OopsLauncher;
use oops_launcher::input;

#[cfg(windows)]
fn window_hwnd(window: &gpui::Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window) {
        Ok(handle) => match handle.as_raw() {
            RawWindowHandle::Win32(win32) => win32.hwnd.get() as isize,
            _ => 0,
        },
        Err(_) => 0,
    }
}

#[cfg(not(windows))]
fn window_hwnd(_window: &gpui::Window) -> isize {
    0
}

fn main() {
    if !oops_launcher::single_instance::acquire_or_signal() {
        return;
    }
    let start_minimized = std::env::args().any(|arg| arg == "--minimized");

    application().run(move |cx: &mut App| {
        cx.bind_keys(input::key_bindings());

        let bounds = Bounds::centered(None, size(px(1200.), px(780.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("OopsLauncher".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_min_size: Some(size(px(940.), px(600.))),
                ..Default::default()
            },
            move |window, cx| {
                let hwnd = window_hwnd(window);
                let view = cx.new(|cx| {
                    let mut this = OopsLauncher::new(cx);
                    this.set_window_handle(hwnd);
                    this
                });
                let entity = view.clone();
                window.on_window_should_close(cx, move |_window, cx| {
                    entity.update(cx, |this, cx| this.on_window_should_close(cx))
                });

                view.update(cx, |this, cx| {
                    cx.observe_window_bounds(window, |_, _, cx| cx.notify())
                        .detach();
                    this.startup(cx);
                });

                let focus_entity = view.clone();
                window.on_next_frame(move |window, cx| {
                    if start_minimized {
                        let hwnd = window_hwnd(window);
                        oops_launcher::platform::hide_hwnd(hwnd);
                    }
                    focus_entity.update(cx, |this, cx| this.focus_initial(window, cx));
                });
                view
            },
        )
        .detach_and_log_err(cx);

        cx.activate(true);
    });
}
