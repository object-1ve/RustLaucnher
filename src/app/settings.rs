//! Settings modal: general, appearance, shortcuts, updates and about tabs.

use gpui::{
    App, ClickEvent, Context, Div, FontWeight, MouseButton, SharedString, Stateful, Window, div,
    img, prelude::*, px, rgb, rgba,
};

use super::{OopsLauncher, SettingsTab};
use crate::model::{parse_css_number, parse_css_px};
use crate::theme::{InputPalette, Theme};

pub(super) fn card(theme: Theme, label: &'static str, children: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(10.))
        .border_1()
        .border_color(rgb(theme.border_soft))
        .bg(rgb(theme.card))
        .mb(px(12.))
        .child(
            div()
                .px(px(16.))
                .pt(px(11.))
                .pb(px(8.))
                .border_b_1()
                .border_color(rgb(theme.border_soft))
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme.text_dim))
                .child(label),
        )
        .child(div().px(px(16.)).py(px(6.)).child(children))
}

fn setting_row(theme: Theme, title: &'static str, hint: &'static str, control: impl IntoElement) -> Div {
    div()
        .py(px(9.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .child(
            div()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(rgb(theme.text_dim))
                        .child(hint),
                ),
        )
        .child(div().flex_none().child(control))
}

fn switch(
    id: &'static str,
    on: bool,
    enabled: bool,
    theme: Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let mut sw = div()
        .id(id)
        .w(px(38.))
        .h(px(22.))
        .p(px(3.))
        .flex()
        .items_center()
        .rounded_full()
        .bg(if on { rgb(theme.accent) } else { rgb(theme.border) })
        .child(
            div()
                .size(px(16.))
                .rounded_full()
                .bg(rgb(0xFFFFFF)),
        );
    sw = if on { sw.justify_end() } else { sw.justify_start() };
    if enabled {
        sw.cursor_pointer()
            .hover(move |style| {
                style.bg(if on {
                    rgb(theme.accent_hover)
                } else {
                    rgb(theme.text_dim)
                })
            })
            .on_click(on_click)
    } else {
        sw.opacity(0.4)
    }
}

fn step_button(id: &'static str, label: &'static str, enabled: bool, theme: Theme, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let mut b = div()
        .id(id)
        .size(px(26.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(theme.border))
        .bg(rgb(theme.card))
        .text_size(px(13.))
        .text_color(rgb(theme.text_muted))
        .child(label);
    if enabled {
        b = b
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
            .on_click(on_click);
    } else {
        b = b.opacity(0.4);
    }
    b
}

fn stepper(
    dec_id: &'static str,
    inc_id: &'static str,
    dec_enabled: bool,
    inc_enabled: bool,
    value: impl Into<SharedString>,
    theme: Theme,
    on_dec: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_inc: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(step_button(dec_id, "−", dec_enabled, theme, on_dec))
        .child(
            div()
                .w(px(58.))
                .text_center()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme.text))
                .child(value.into()),
        )
        .child(step_button(inc_id, "+", inc_enabled, theme, on_inc))
}

fn segmented(id_a: &'static str, label_a: &'static str, id_b: &'static str, label_b: &'static str, a_active: bool, theme: Theme, on_a: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static, on_b: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Div {
    fn seg(id: &'static str, label: &'static str, active: bool, theme: Theme, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
        let b = div()
            .id(id)
            .h(px(28.))
            .px(px(12.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .text_size(px(12.))
            .child(label);
        if active {
            b.bg(rgb(theme.accent_soft))
                .text_color(rgb(theme.accent))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .on_click(on_click)
        } else {
            b.text_color(rgb(theme.text_muted))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                .on_click(on_click)
        }
    }
    div()
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(8.))
        .bg(rgb(theme.bg))
        .border_1()
        .border_color(rgb(theme.border_soft))
        .child(seg(id_a, label_a, a_active, theme, on_a))
        .child(seg(id_b, label_b, !a_active, theme, on_b))
}

impl OopsLauncher {
    pub(super) fn render_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if !self.settings_open {
            return None;
        }
        let theme = self.theme();
        let tab = self.settings_tab;

        let mut sidebar = div()
            .w(px(172.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme.bg))
            .border_r_1()
            .border_color(rgb(theme.border_soft))
            .pt(px(18.))
            .px(px(10.))
            .child(
                div()
                    .px(px(8.))
                    .pb(px(12.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.text_bright))
                            .child("设置"),
                    )
                    .child(
                        div()
                            .pt(px(2.))
                            .text_size(px(10.))
                            .text_color(rgb(theme.text_dim))
                            .child("OopsLauncher · GPUI"),
                    ),
            );
        for item in SettingsTab::ALL {
            let active = tab == item;
            let show_update_badge = item == SettingsTab::Update && self.update_available();
            let mut row = div()
                .id(SharedString::from(format!("settings-tab-{tab_id}", tab_id = item.label())))
                .h(px(36.))
                .px(px(10.))
                .mb(px(2.))
                .flex()
                .items_center()
                .gap(px(9.))
                .rounded(px(7.))
                .text_size(px(13.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings_tab = item;
                    cx.notify();
                }))
                .child(div().w(px(16.)).text_center().child(item.glyph()))
                .child(item.label());
            if show_update_badge {
                row = row.child(
                    div()
                        .ml_auto()
                        .px(px(5.))
                        .py(px(1.))
                        .rounded(px(4.))
                        .bg(rgb(theme.accent))
                        .text_size(px(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.on_accent))
                        .child("新"),
                );
            }
            row = if active {
                row.bg(rgb(theme.active))
                    .text_color(rgb(theme.accent))
                    .font_weight(FontWeight::SEMIBOLD)
            } else {
                row.text_color(rgb(theme.text_muted))
                    .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
            };
            sidebar = sidebar.child(row);
        }
        sidebar = sidebar.child(
            div()
                .mt_auto()
                .pb(px(14.))
                .px(px(8.))
                .text_size(px(10.))
                .text_color(rgb(theme.text_dim))
                .child("Esc 关闭设置"),
        );

        let description = match tab {
            SettingsTab::General => "配置系统集成、自启动与最近打开记录",
            SettingsTab::Appearance => "主题、强调色、图标大小与布局",
            SettingsTab::Shortcuts => "全局快捷键与通知测试",
            SettingsTab::Update => "检查并安装 GitHub Release 中的新版本",
            SettingsTab::About => "版本信息、数据目录与快捷操作",
        };

        let body: Div = match tab {
            SettingsTab::General => self.render_settings_general(theme, cx),
            SettingsTab::Appearance => self.render_settings_appearance(theme, cx),
            SettingsTab::Shortcuts => self.render_settings_shortcuts(theme, cx),
            SettingsTab::Update => self.render_settings_update_tab(cx),
            SettingsTab::About => self.render_settings_about(theme, cx),
        };

        let main = div()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .px(px(24.))
                    .py(px(14.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(rgb(theme.border_soft))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme.text_bright))
                                    .child(tab.label()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(theme.text_dim))
                                    .child(description),
                            ),
                    )
                    .child(
                        div()
                            .id("settings-close-x")
                            .size(px(27.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.))
                            .text_size(px(13.))
                            .text_color(rgb(theme.text_muted))
                            .cursor_pointer()
                            .hover(|style| {
                                style.bg(rgb(theme.danger)).text_color(rgb(theme.on_accent))
                            })
                            .child("✕")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_settings(window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .px(px(22.))
                    .py(px(16.))
                    .child(body),
            );

        let panel = div()
            .occlude()
            .w(px(820.))
            .h(px(590.))
            .flex()
            .flex_row()
            .rounded(px(12.))
            .overflow_hidden()
            .bg(rgb(theme.popup))
            .border_1()
            .border_color(rgb(theme.border))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(sidebar)
            .child(main);

        let _ = (window, InputPalette::default());
        Some(
            div()
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(theme.overlay))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_settings(window, cx)),
                )
                .child(panel),
        )
    }

    fn render_settings_general(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let general = &self.settings.general;
        let auto_start = general.auto_start;
        let auto_min = general.auto_start_minimized;
        let minimize_to_tray = general.minimize_to_tray;
        let hide_taskbar = general.hide_taskbar;
        let hide_after_launch = general.hide_after_launch;
        let recent = general.recent_count;

        div()
            .flex()
            .flex_col()
            .child(card(
                theme,
                "系统",
                div()
                    .flex()
                    .flex_col()
                    .child(setting_row(
                        theme,
                        "开机自启动",
                        "登录 Windows 时自动启动 OopsLauncher（使用登录计划任务，避免 Run 键排队）",
                        switch(
                            "set-auto-start",
                            auto_start,
                            true,
                            theme,
                            cx.listener(|this, _, _, cx| this.toggle_auto_start(cx)),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "开机静默启动",
                        "自启动时传入 --minimized，以隐藏窗口方式启动",
                        switch(
                            "set-auto-min",
                            auto_min,
                            auto_start,
                            theme,
                            cx.listener(|this, _, _, cx| this.toggle_auto_start_minimized(cx)),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "关闭窗口时最小化到系统托盘",
                        "点击关闭按钮隐藏到系统托盘后台；单击托盘图标或使用「显示/隐藏」快捷键唤回",
                        switch(
                            "set-min-tray",
                            minimize_to_tray,
                            true,
                            theme,
                            cx.listener(|this, _, _, cx| this.toggle_minimize_to_tray(cx)),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "隐藏任务栏图标",
                        "从任务栏移除本应用按钮（保留窗口与全局快捷键）",
                        switch(
                            "set-hide-taskbar",
                            hide_taskbar,
                            true,
                            theme,
                            cx.listener(|this, _, _, cx| this.toggle_hide_taskbar(cx)),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "启动后隐藏主界面",
                        "打开任意启动项后自动隐藏主窗口",
                        switch(
                            "set-hide-after",
                            hide_after_launch,
                            true,
                            theme,
                            cx.listener(|this, _, _, cx| this.toggle_hide_after_launch(cx)),
                        ),
                    )),
            ))
            .child(card(
                theme,
                "最近打开",
                setting_row(
                    theme,
                    "最近打开记录数量",
                    "搜索面板空查询时显示的最多历史条数，设为 0 可关闭",
                    stepper(
                        "recent-dec",
                        "recent-inc",
                        recent > 0,
                        recent < 50,
                        format!("{recent} 条"),
                        theme,
                        cx.listener(|this, _, _, cx| this.adjust_recent_count(-1, cx)),
                        cx.listener(|this, _, _, cx| this.adjust_recent_count(1, cx)),
                    ),
                ),
            ))
            .child(card(
                theme,
                "界面语言",
                setting_row(
                    theme,
                    "简体中文",
                    "当前原生版本仅提供简体中文界面",
                    div()
                        .px(px(9.))
                        .py(px(3.))
                        .rounded(px(6.))
                        .bg(rgb(theme.bg))
                        .text_size(px(11.))
                        .text_color(rgb(theme.text_dim))
                        .child("zh-CN"),
                ),
            ))
    }

    fn render_settings_appearance(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let appearance = &self.settings.appearance;
        let is_dark = appearance.theme == "dark";
        let accent = appearance.css.primary_color.clone();
        let icon_size = appearance.icon_size;
        let sidebar_width = appearance.sidebar_width;
        let is_list = appearance.item_layout == "list";
        let show_name = appearance.show_file_name;
        let show_open_count = appearance.show_open_count;
        let transparency = appearance.transparency;
        let css_radius = parse_css_px(&appearance.css.border_radius, 4.0);
        let css_margin = parse_css_px(&appearance.css.item_margin, 4.0);
        let css_padding = parse_css_px(&appearance.css.item_padding, 8.0);
        let css_font = parse_css_px(&appearance.css.font_size, 13.0);
        let css_line = parse_css_number(&appearance.css.line_height, 1.4);

        let light_selected = !is_dark;
        let mut theme_cards = div().flex().gap(px(12.));
        for (name, label, dark) in [("light", "浅色模式", false), ("dark", "深色模式", true)] {
            let selected = if dark { is_dark } else { light_selected };
            let preview_bg = if dark { 0x1B1F27 } else { 0xF3F5F8 };
            let preview_side = if dark { 0x262C38 } else { 0xE2E6EE };
            let preview_card = if dark { 0x333B4B } else { 0xFFFFFF };
            let preview_text = if dark { 0xD8DDE7 } else { 0x30343D };
            let mut c = div()
                .id(if dark { "theme-dark" } else { "theme-light" })
                .flex_1()
                .p(px(8.))
                .rounded(px(9.))
                .border_2()
                .border_color(if selected {
                    rgb(theme.accent)
                } else {
                    rgb(theme.border_soft)
                })
                .bg(if selected {
                    rgb(theme.accent_soft)
                } else {
                    rgb(theme.card)
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_theme_name(name, cx);
                }))
                .child(
                    div()
                        .h(px(64.))
                        .rounded(px(6.))
                        .bg(rgb(preview_bg))
                        .p(px(7.))
                        .flex()
                        .gap(px(6.))
                        .child(div().w(px(22.)).h_full().rounded(px(4.)).bg(rgb(preview_side)))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(5.))
                                .justify_center()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.))
                                        .child(
                                            div()
                                                .size(px(10.))
                                                .rounded_full()
                                                .bg(rgb(theme.accent)),
                                        )
                                        .child(
                                            div()
                                                .h(px(4.))
                                                .w(px(40.))
                                                .rounded(px(2.))
                                                .bg(rgb(preview_text)),
                                        ),
                                )
                                .child(div().h(px(20.)).rounded(px(4.)).bg(rgb(preview_card))),
                        ),
                )
                .child(
                    div()
                        .pt(px(7.))
                        .px(px(2.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme.text))
                                .child(label),
                        )
                        .when(selected, |el| {
                            el.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(theme.accent))
                                    .child("✓"),
                            )
                        }),
                );
            if !selected {
                c = c.hover(|style| style.border_color(rgb(theme.text_dim)));
            }
            theme_cards = theme_cards.child(c);
        }

        let swatches: [(&'static str, &'static str); 7] = [
            ("#2B66D2", "经典蓝"),
            ("#42A1FF", "晴空蓝"),
            ("#7C5CFF", "紫罗兰"),
            ("#1E9E6A", "翡翠绿"),
            ("#D97706", "琥珀橙"),
            ("#C2373A", "珊瑚红"),
            ("#C2418C", "莓果粉"),
        ];
        let mut palette = div().flex().flex_wrap().items_center().gap(px(8.));
        for (hex, label) in swatches {
            let selected = accent.eq_ignore_ascii_case(hex);
            let color = crate::theme::parse_hex_color(hex).unwrap_or(theme.accent);
            let mut dot = div()
                .id(SharedString::from(format!("accent-{hex}")))
                .size(px(30.))
                .relative()
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .border_2()
                .border_color(if selected {
                    rgb(theme.text)
                } else {
                    rgb(theme.border_soft)
                })
                .cursor_pointer()
                .hover(|style| style.border_color(rgb(theme.text_dim)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_accent(hex, cx);
                }))
                .child(div().size(px(22.)).rounded_full().bg(rgb(color)));
            if selected {
                dot = dot.child(
                    div()
                        .absolute()
                        .text_size(px(11.))
                        .text_color(rgb(0xFFFFFF))
                        .child("✓"),
                );
            }
            palette = palette.child(dot).child(
                div()
                    .mr(px(4.))
                    .text_size(px(10.))
                    .text_color(if selected {
                        rgb(theme.text)
                    } else {
                        rgb(theme.text_dim)
                    })
                    .child(label),
            );
        }

        div()
            .flex()
            .flex_col()
            .child(card(theme, "主题预设", theme_cards))
            .child(card(
                theme,
                "主题色",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(palette)
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(rgb(theme.text_dim))
                            .child(format!("当前强调色: {accent}")),
                    ),
            ))
            .child(card(
                theme,
                "快速调整",
                div()
                    .flex()
                    .flex_col()
                    .child(setting_row(
                        theme,
                        "图标大小",
                        "主界面网格 / 列表中的图标尺寸",
                        stepper(
                            "icon-size-dec",
                            "icon-size-inc",
                            icon_size > 32.,
                            icon_size < 128.,
                            format!("{:.0} px", icon_size),
                            theme,
                            cx.listener(|this, _, _, cx| {
                                let next = (this.settings.appearance.icon_size - 8.).max(32.);
                                this.set_icon_size(next, cx);
                            }),
                            cx.listener(|this, _, _, cx| {
                                let next = (this.settings.appearance.icon_size + 8.).min(128.);
                                this.set_icon_size(next, cx);
                            }),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "布局模式",
                        "网格平铺或单列列表",
                        segmented(
                            "layout-tile",
                            "▦ 网格",
                            "layout-list",
                            "☰ 列表",
                            !is_list,
                            theme,
                            cx.listener(|this, _, _, cx| this.set_item_layout("tile", cx)),
                            cx.listener(|this, _, _, cx| this.set_item_layout("list", cx)),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "显示文件名",
                        "在图标下方显示启动项名称",
                        switch(
                            "set-show-name",
                            show_name,
                            true,
                            theme,
                            cx.listener(|this, _, _, cx| this.toggle_show_file_name(cx)),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "显示打开次数",
                        "在网格启动项左上角显示打开次数角标",
                        switch(
                            "set-show-open-count",
                            show_open_count,
                            true,
                            theme,
                            cx.listener(|this, _, _, cx| this.toggle_show_open_count(cx)),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "侧边栏宽度",
                        "左侧导航栏的像素宽度",
                        stepper(
                            "side-w-dec",
                            "side-w-inc",
                            sidebar_width > 120.,
                            sidebar_width < 260.,
                            format!("{:.0} px", sidebar_width),
                            theme,
                            cx.listener(|this, _, _, cx| {
                                let next = (this.settings.appearance.sidebar_width - 10.).max(120.);
                                this.set_sidebar_width(next, cx);
                            }),
                            cx.listener(|this, _, _, cx| {
                                let next = (this.settings.appearance.sidebar_width + 10.).min(260.);
                                this.set_sidebar_width(next, cx);
                            }),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "窗口透明度",
                        "100% 为完全不透明；调低后窗口背景变淡",
                        stepper(
                            "opacity-dec",
                            "opacity-inc",
                            transparency > 0.51,
                            transparency < 0.99,
                            format!("{:.0}%", transparency * 100.),
                            theme,
                            cx.listener(|this, _, _, cx| {
                                let next = (this.settings.appearance.transparency - 0.05).max(0.5);
                                this.set_transparency(next, cx);
                            }),
                            cx.listener(|this, _, _, cx| {
                                let next = (this.settings.appearance.transparency + 0.05).min(1.0);
                                this.set_transparency(next, cx);
                            }),
                        ),
                    )),
            ))
            .child(card(
                theme,
                "启动项样式",
                div()
                    .flex()
                    .flex_col()
                    .child(setting_row(
                        theme,
                        "边框圆角",
                        "启动项悬停底板的圆角，兼容原版 border-radius",
                        stepper(
                            "css-radius-dec",
                            "css-radius-inc",
                            css_radius > 0.01,
                            css_radius < 11.99,
                            format!("{css_radius:.0} px"),
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.adjust_css_metric("border_radius", -1.0, cx)
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.adjust_css_metric("border_radius", 1.0, cx)
                            }),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "项目间距",
                        "启动项之间的间隔，兼容原版 item-margin",
                        stepper(
                            "css-margin-dec",
                            "css-margin-inc",
                            css_margin > 0.01,
                            css_margin < 15.99,
                            format!("{css_margin:.0} px"),
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.adjust_css_metric("item_margin", -2.0, cx)
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.adjust_css_metric("item_margin", 2.0, cx)
                            }),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "项目内边距",
                        "启动项内容的内边距，兼容原版 item-padding",
                        stepper(
                            "css-padding-dec",
                            "css-padding-inc",
                            css_padding > 0.01,
                            css_padding < 15.99,
                            format!("{css_padding:.0} px"),
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.adjust_css_metric("item_padding", -2.0, cx)
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.adjust_css_metric("item_padding", 2.0, cx)
                            }),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "名称字号",
                        "启动项显示名的字体大小，兼容原版 font-size",
                        stepper(
                            "css-font-dec",
                            "css-font-inc",
                            css_font > 10.01,
                            css_font < 17.99,
                            format!("{css_font:.0} px"),
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.adjust_css_metric("font_size", -1.0, cx)
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.adjust_css_metric("font_size", 1.0, cx)
                            }),
                        ),
                    ))
                    .child(setting_row(
                        theme,
                        "名称行高",
                        "启动项显示名的行高倍数，兼容原版 line-height",
                        stepper(
                            "css-line-dec",
                            "css-line-inc",
                            css_line > 1.01,
                            css_line < 1.99,
                            format!("{css_line:.1}"),
                            theme,
                            cx.listener(|this, _, _, cx| {
                                this.adjust_css_metric("line_height", -0.1, cx)
                            }),
                            cx.listener(|this, _, _, cx| {
                                this.adjust_css_metric("line_height", 0.1, cx)
                            }),
                        ),
                    )),
            ))
    }

    fn render_settings_shortcuts(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let shortcuts = &self.settings.shortcuts;
        let rows: [(&'static str, &'static str, &'static str, &str, &[&'static str], bool); 3] = [
            (
                "显示 / 隐藏主窗口",
                "在任意程序中切换 OopsLauncher 的显示与隐藏",
                "show-hide",
                &shortcuts.show_hide,
                &["Alt+Shift+Q", "Alt+Shift+Space", "Ctrl+Alt+Space"],
                false,
            ),
            (
                "复制当前时间",
                "将当前时间以 YYYY-MM-DD_HH-MM-SS 格式写入剪贴板并发送系统通知",
                "copy-time",
                &shortcuts.copy_time,
                &["Alt+T", "Ctrl+Alt+T", "Alt+Shift+T"],
                true,
            ),
            (
                "测试通知",
                "触发一条系统通知气泡与应用内提示",
                "test-notify",
                &shortcuts.test_notification,
                &["Ctrl+Alt+N", "Ctrl+Shift+N"],
                true,
            ),
        ];

        let mut list = div().flex().flex_col();
        for (action, (title, hint, key, current, presets, has_test)) in rows.into_iter().enumerate() {
            let mut chips = div().flex().flex_wrap().items_center().gap(px(5.));
            for preset in presets {
                let selected = current == *preset;
                let chord = preset.to_string();
                let mut chip = div()
                    .id(SharedString::from(format!("shortcut-{key}-{preset}")))
                    .h(px(26.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .rounded(px(5.))
                    .border_1()
                    .border_color(if selected {
                        rgb(theme.accent)
                    } else {
                        rgb(theme.border)
                    })
                    .bg(if selected {
                        rgb(theme.accent_soft)
                    } else {
                        rgb(theme.card)
                    })
                    .text_size(px(11.))
                    .text_color(if selected {
                        rgb(theme.accent)
                    } else {
                        rgb(theme.text_muted)
                    })
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                    .child(*preset)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_shortcut_preset(action, &chord, cx);
                    }));
                if selected {
                    chip = chip.font_weight(FontWeight::SEMIBOLD);
                }
                chips = chips.child(chip);
            }
            if has_test {
                let test_label = if action == 1 { "复制测试" } else { "触发测试" };
                chips = chips.child(
                    div()
                        .id(SharedString::from(format!("shortcut-test-{key}")))
                        .h(px(26.))
                        .px(px(9.))
                        .flex()
                        .items_center()
                        .rounded(px(5.))
                        .bg(rgb(theme.bg))
                        .border_1()
                        .border_color(rgb(theme.border_soft))
                        .text_size(px(11.))
                        .text_color(rgb(theme.accent))
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(theme.hover)))
                        .child(test_label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if action == 1 {
                                this.trigger_copy_time(cx);
                            } else {
                                this.trigger_test_notification(cx);
                            }
                        })),
                );
            }
            list = list.child(setting_row(theme, title, hint, chips));
        }

        let mut content = div()
            .flex()
            .flex_col()
            .child(card(theme, "全局快捷键", list))
            .child(
                div()
                    .px(px(2.))
                    .text_size(px(11.))
                    .line_height(px(18.))
                    .text_color(rgb(theme.text_dim))
                    .child("快捷键通过 Windows RegisterHotKey 注册，修改后立即生效；如组合键已被其他程序占用会显示提示，请换一个预设。"),
            );
        if !self.hotkey_errors.is_empty() {
            let mut boxed = div()
                .mt(px(10.))
                .px(px(12.))
                .py(px(9.))
                .rounded(px(8.))
                .bg(rgb(theme.danger_soft))
                .border_1()
                .border_color(rgb(theme.danger))
                .flex()
                .flex_col()
                .gap(px(3.))
                .text_size(px(11.))
                .text_color(rgb(theme.danger));
            for error in &self.hotkey_errors {
                boxed = boxed.child(format!("• {error}"));
            }
            content = content.child(boxed);
        }
        content
    }

    fn render_settings_about(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let data_dir = self.storage.data_dir().to_string_lossy().to_string();
        let file_count = self.files.len();
        let category_count = self.categories.len();
        let favorite_count = self.favorites.len();
        let dir = data_dir.clone();
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .p(px(16.))
                    .mb(px(12.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(theme.border_soft))
                    .bg(rgb(theme.card))
                    .child(img(self.logo.clone()).size(px(58.)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .text_size(px(20.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme.text_bright))
                                            .child("OopsLauncher"),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded(px(4.))
                                            .bg(rgb(theme.accent_soft))
                                            .text_size(px(10.))
                                            .text_color(rgb(theme.accent))
                                            .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(theme.text_muted))
                                    .child("基于 Rust + GPUI 的原生重构版桌面启动器与文件管理器"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(theme.text_dim))
                                    .child("去掉了 Tauri / WebView 运行时，保留原有 SQLite 数据结构与启动项"),
                            ),
                    ),
            )
            .child(card(
                theme,
                "数据与兼容",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(9.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .px(px(9.))
                                    .py(px(6.))
                                    .rounded(px(6.))
                                    .bg(rgb(theme.bg))
                                    .border_1()
                                    .border_color(rgb(theme.border_soft))
                                    .text_size(px(11.))
                                    .text_color(rgb(theme.text_muted))
                                    .truncate()
                                    .child(data_dir.clone()),
                            )
                            .child(
                                div()
                                    .id("about-copy-dir")
                                    .flex_none()
                                    .h(px(28.))
                                    .px(px(9.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(rgb(theme.border))
                                    .bg(rgb(theme.card))
                                    .text_size(px(11.))
                                    .text_color(rgb(theme.text_muted))
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                                    .child("复制路径")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.copy_text(dir.clone(), cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(stat_tile("启动项", &file_count.to_string(), theme))
                            .child(stat_tile("分类", &category_count.to_string(), theme))
                            .child(stat_tile("收藏路径", &favorite_count.to_string(), theme)),
                    ),
            ))
            .child(card(
                theme,
                "快捷操作",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(7.))
                    .text_size(px(12.))
                    .text_color(rgb(theme.text_muted))
                    .child("Tab / Ctrl+F  打开跨分类全局搜索")
                    .child("F2  重命名资源管理器选中项      Delete  移到回收站")
                    .child("Ctrl+C / Ctrl+X / Ctrl+V  资源管理器复制、剪切、粘贴")
                    .child("把文件或快捷方式拖入窗口即可添加到当前分类")
                    .child("右键分类可重命名、上移下移、删除；右键启动项可编辑信息与复制到分类"),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .id("about-github")
                            .h(px(32.))
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .rounded(px(7.))
                            .border_1()
                            .border_color(rgb(theme.border))
                            .bg(rgb(theme.card))
                            .text_size(px(12.))
                            .text_color(rgb(theme.text_muted))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(theme.hover)).text_color(rgb(theme.text)))
                            .child("打开原项目 GitHub")
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.open_url("https://github.com/object-1ve/OopsLauncher");
                                this.toast_info("已在浏览器打开原项目主页", cx);
                            })),
                    )
                    .child(
                        div()
                            .id("about-quit")
                            .h(px(32.))
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .rounded(px(7.))
                            .border_1()
                            .border_color(rgb(theme.danger))
                            .bg(rgb(theme.danger_soft))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme.danger))
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(theme.danger)).text_color(rgb(theme.on_accent)))
                            .child("退出应用")
                            .on_click(cx.listener(|this, _, _, cx| this.quit_app(cx))),
                    ),
            )
    }
}

fn stat_tile(label: &'static str, value: &str, theme: Theme) -> Div {
    div()
        .flex_1()
        .px(px(12.))
        .py(px(9.))
        .rounded(px(8.))
        .bg(rgb(theme.bg))
        .border_1()
        .border_color(rgb(theme.border_soft))
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(px(17.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme.text_bright))
                .child(value.to_string()),
        )
        .child(
            div()
                .text_size(px(10.))
                .text_color(rgb(theme.text_dim))
                .child(label),
        )
}
