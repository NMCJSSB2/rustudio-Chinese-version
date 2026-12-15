//! Interactive live Theme Customizer modal (`File > Customize Theme…`,
//! `Manage Addons > Appearance > Customize Theme…`, and `Studio Settings`).
//!
//! Lets users tweak both the **UI Theme** and **Script Editor** syntax/chrome
//! theme live — either in one click via Quick Palette / Match UI Surfaces or
//! token-by-token — and save the result as a first-class user theme addon
//! (`custom.<slug>`) that works across Desktop and Web.

use std::collections::HashMap;

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Vec2,
};
use rustudio_addons::{
    AddonSource, Appearance, Rgba, STUDIO_SETTINGS_SCRIPT_THEME_ID, ScriptTheme, TokenStyle,
    UiTheme, contrast_ratio,
};
use rustudio_engine::{theme, ti};

use super::rgba_to_color32;

const QUICK_ACCENTS: &[(&str, [u8; 3])] = &[
    ("Studio 蓝", [51, 95, 255]),
    ("Sky", [14, 165, 233]),
    ("Cyan", [6, 182, 212]),
    ("Emerald", [16, 185, 129]),
    ("Amber", [245, 158, 11]),
    ("Orange", [249, 115, 22]),
    ("Rose", [244, 63, 94]),
    ("Pink", [236, 72, 153]),
    ("Violet", [139, 92, 246]),
    ("Crimson", [220, 38, 38]),
];

const LUAU_PREVIEW_SNIPPET: &str = "\
-- Live Luau syntax preview
local Players = game:GetService(\"Players\")
type Stats = { score: number, alive: boolean }

function greet(name: string, count: number): string
    return `Hello, {name}! #{count}\\n`
end";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum CustomizerTab {
    #[default]
    Ui,
    Script,
}

pub struct ThemeCustomizerDialog {
    pub open: bool,
    initialized: bool,
    active_tab: CustomizerTab,
    draft: UiTheme,
    baseline: UiTheme,
    base_preset_id: String,
    script_draft: ScriptTheme,
    script_baseline: ScriptTheme,
    script_base_preset_id: String,
    /// Whether the Script Editor theme has been customized (or existed on the
    /// user addon being edited) and should be bundled into the saved addon.
    script_customized: bool,
    /// When editing an existing user-installed theme addon, holds its addon ID
    /// so "更新主题" writes in place. `None` when starting from a built-in.
    editing_addon_id: Option<String>,
    /// In-progress hex text edits keyed by token key so typing is smooth.
    hex_edits: HashMap<&'static str, String>,
    status: Option<(bool, String)>,
    dirty: bool,
}

impl Default for ThemeCustomizerDialog {
    fn default() -> Self {
        let base = UiTheme::base_dark();
        let script_base = ScriptTheme::base_dark();
        Self {
            open: false,
            initialized: false,
            active_tab: CustomizerTab::Ui,
            base_preset_id: base.id.clone(),
            baseline: base.clone(),
            draft: base,
            script_base_preset_id: STUDIO_SETTINGS_SCRIPT_THEME_ID.to_string(),
            script_baseline: script_base.clone(),
            script_draft: script_base,
            script_customized: false,
            editing_addon_id: None,
            hex_edits: HashMap::new(),
            status: None,
            dirty: false,
        }
    }
}

impl ThemeCustomizerDialog {
    /// Opens the customizer seeded from the currently active UI & Script themes.
    pub fn open_for_active(&mut self) {
        let (theme_data, source, addon_id) = super::active_ui_theme_entry();
        self.load_seed(theme_data, source, addon_id);
        self.open = true;
    }

    /// Opens the customizer seeded from a specific UI theme ID (falling back to active).
    pub fn open_for_theme_id(&mut self, theme_id: &str) {
        if let Some((theme_data, source, addon_id)) = super::ui_theme_entry(theme_id) {
            self.load_seed(theme_data, source, addon_id);
            self.open = true;
        } else {
            self.open_for_active();
        }
    }

    fn load_seed(&mut self, mut seed: UiTheme, source: AddonSource, addon_id: String) {
        let is_user = !matches!(source, AddonSource::BuiltIn);
        self.base_preset_id = seed.id.clone();

        // If editing an existing user addon that already bundles a script theme,
        // seed from that companion script theme; otherwise seed from the active one.
        let companion_script = if is_user {
            super::script_theme_by_id(&addon_id)
        } else {
            None
        };
        let (script_seed, script_preset_id, has_companion) = match companion_script {
            Some(st) => {
                let id = st.id.clone();
                (st, id, true)
            }
            None => {
                let (st, id) = super::active_script_theme_seed(seed.appearance);
                (st, id, false)
            }
        };

        if is_user {
            self.editing_addon_id = Some(addon_id);
        } else {
            self.editing_addon_id = None;
            seed.name = format!("Custom {}", seed.name);
        }
        self.baseline = seed.clone();
        self.draft = seed;
        self.script_baseline = script_seed.clone();
        self.script_draft = script_seed;
        self.script_base_preset_id = script_preset_id;
        self.script_customized = has_companion;
        self.hex_edits.clear();
        self.status = None;
        self.dirty = false;
        self.initialized = true;
    }

    fn switch_base_preset(&mut self, theme_id: &str) {
        if let Some((mut preset, _source, _addon_id)) = super::ui_theme_entry(theme_id) {
            self.base_preset_id = preset.id.clone();
            let keep_name = !self.draft.name.trim().is_empty()
                && (self.editing_addon_id.is_some() || self.draft.name != self.baseline.name);
            if keep_name {
                preset.name = self.draft.name.clone();
            } else {
                preset.name = format!("Custom {}", preset.name);
            }
            self.baseline = preset.clone();
            self.draft = preset;
            self.hex_edits.clear();
            self.dirty = true;
            super::preview_ui_theme(&self.draft);
        }
    }

    fn switch_script_preset(&mut self, theme_id: &str) {
        let preset = if theme_id == STUDIO_SETTINGS_SCRIPT_THEME_ID {
            match self.draft.appearance {
                Appearance::Dark => ScriptTheme::base_dark(),
                Appearance::Light => ScriptTheme::base_light(),
            }
        } else if let Some(st) = super::script_theme_by_id(theme_id) {
            st
        } else {
            return;
        };
        self.script_base_preset_id = theme_id.to_string();
        self.script_baseline = preset.clone();
        self.script_draft = preset;
        self.hex_edits.clear();
        self.script_customized = true;
        self.dirty = true;
        super::preview_script_theme(&self.script_draft);
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        if !self.initialized {
            self.open_for_active();
        }

        let mut open = self.open;
        let mut ui_changed = false;
        let mut script_changed = false;
        let mut save_overwrite: Option<bool> = None;
        let mut cancel_requested = false;
        let mut reset_requested = false;
        let mut copy_toml_requested = false;
        let mut switch_preset: Option<String> = None;
        let mut switch_script_preset: Option<String> = None;

        let screen = ctx.content_rect();
        let max_w = (screen.width() - 24.0).max(320.0);
        let max_h = (screen.height() - 32.0).max(300.0);
        let default_w = max_w.clamp(430.0_f32.min(max_w), 488.0_f32.min(max_w));
        let default_h = max_h.clamp(540.0_f32.min(max_h), 700.0_f32.min(max_h));
        let default_pos = Pos2::new(
            (screen.max.x - default_w - 20.0).max(screen.min.x + 8.0),
            (screen.center().y - default_h * 0.5).max(screen.min.y + 8.0),
        );

        egui::Window::new("自定义主题")
            .id(egui::Id::new("theme_customizer_modal"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_pos(default_pos)
            .default_size(Vec2::new(default_w, default_h))
            .min_size(Vec2::new(370.0_f32.min(max_w), 400.0_f32.min(max_h)))
            .show(ctx, |ui| {
                // --- Status banner ---
                if let Some((is_err, msg)) = &self.status.clone() {
                    let bg = if *is_err {
                        theme::error().gamma_multiply(0.18)
                    } else {
                        theme::success().gamma_multiply(0.18)
                    };
                    let fg = if *is_err { theme::error() } else { theme::success() };
                    egui::Frame::new()
                        .fill(bg)
                        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.55)))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(msg).small().color(theme::text()));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(egui::Button::new(RichText::new("Dismiss").small()).frame(false))
                                        .clicked()
                                    {
                                        self.status = None;
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);
                }

                // --- Top Header: Name + Tab Switcher ---
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Name").small().strong().color(theme::text_dim()));
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.draft.name)
                            .hint_text("我的自定义主题")
                            .desired_width((ui.available_width() - 4.0).max(120.0)),
                    );
                    if resp.changed() {
                        self.dirty = true;
                    }
                });
                ui.add_space(5.0);

                // Segmented tab bar: UI Theme | Script Editor
                ui.horizontal(|ui| {
                    let is_ui = self.active_tab == CustomizerTab::Ui;
                    let is_script = self.active_tab == CustomizerTab::Script;
                    if ui
                        .selectable_label(is_ui, RichText::new("界面主题").strong())
                        .clicked()
                        && !is_ui
                    {
                        self.active_tab = CustomizerTab::Ui;
                        self.hex_edits.clear();
                    }
                    let script_label = if self.script_customized {
                        "脚本编辑器 ●"
                    } else {
                        "脚本编辑器"
                    };
                    if ui
                        .selectable_label(is_script, RichText::new(script_label).strong())
                        .clicked()
                        && !is_script
                    {
                        self.active_tab = CustomizerTab::Script;
                        self.hex_edits.clear();
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let is_light = self.draft.appearance == Appearance::Light;
                        if ui.selectable_label(is_light, "Light").clicked() && !is_light {
                            self.draft.appearance = Appearance::Light;
                            self.script_draft.appearance = Appearance::Light;
                            ui_changed = true;
                        }
                        if ui.selectable_label(!is_light, "Dark").clicked() && is_light {
                            self.draft.appearance = Appearance::Dark;
                            self.script_draft.appearance = Appearance::Dark;
                            ui_changed = true;
                        }
                    });
                });

                ui.add_space(4.0);

                // Per-tab Base Preset row + Live Preview
                match self.active_tab {
                    CustomizerTab::Ui => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Base").small().strong().color(theme::text_dim()));
                            let choices = super::ui_theme_choices();
                            let cur_label = choices
                                .iter()
                                .find(|(id, _, _)| *id == self.base_preset_id)
                                .map(|(_, name, _)| name.clone())
                                .unwrap_or_else(|| self.base_preset_id.clone());
                            egui::ComboBox::from_id_salt("theme_customizer_base_preset")
                                .width(200.0)
                                .selected_text(cur_label)
                                .show_ui(ui, |ui| {
                                    for (id, name, app) in &choices {
                                        let selected = *id == self.base_preset_id;
                                        let label = format!("{name} ({})", app.label());
                                        if ui.selectable_label(selected, label).clicked() && !selected {
                                            switch_preset = Some(id.clone());
                                        }
                                    }
                                });
                        });
                        ui.add_space(5.0);
                        draw_mini_preview(ui, &self.draft);
                    }
                    CustomizerTab::Script => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Base").small().strong().color(theme::text_dim()));
                            let choices = super::script_theme_choices();
                            let cur_label = choices
                                .iter()
                                .find(|(id, _)| *id == self.script_base_preset_id)
                                .map(|(_, label)| label.clone())
                                .unwrap_or_else(|| self.script_base_preset_id.clone());
                            egui::ComboBox::from_id_salt("theme_customizer_script_preset")
                                .width(195.0)
                                .selected_text(cur_label)
                                .show_ui(ui, |ui| {
                                    for (id, label) in &choices {
                                        let selected = *id == self.script_base_preset_id;
                                        if ui.selectable_label(selected, label).clicked() && !selected {
                                            switch_script_preset = Some(id.clone());
                                        }
                                    }
                                });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .small_button("匹配界面表面")
                                    .on_hover_text(
                                        "从界面主题同步编辑器背景、装订线、选择与自动完成表面",
                                    )
                                    .clicked()
                                {
                                    sync_script_chrome_from_ui(&mut self.script_draft, &self.draft);
                                    self.hex_edits.clear();
                                    script_changed = true;
                                }
                            });
                        });
                        ui.add_space(5.0);
                        draw_script_preview(ui, &self.script_draft);
                    }
                }

                ui.add_space(6.0);
                ui.separator();

                // Reserve space at bottom for the fixed footer bar.
                let footer_h = 34.0;
                let scroll_h = (ui.available_height() - footer_h - 6.0).max(120.0);

                egui::ScrollArea::vertical()
                    .id_salt(("theme_customizer_scroll", self.active_tab as u8))
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let content_w = (ui.available_width() - 12.0).max(260.0);
                        ui.set_width(content_w);
                        ui.add_space(4.0);

                        match self.active_tab {
                            CustomizerTab::Ui => {
                                if self.draw_ui_tab_body(ui) {
                                    ui_changed = true;
                                }
                            }
                            CustomizerTab::Script => {
                                if self.draw_script_tab_body(ui) {
                                    script_changed = true;
                                }
                            }
                        }
                        ui.add_space(6.0);
                    });

                ui.separator();
                ui.add_space(4.0);

                // --- Footer Bar ---
                ui.horizontal(|ui| {
                    let save_label = if self.editing_addon_id.is_some() {
                        "更新主题"
                    } else {
                        "保存主题"
                    };
                    let accent = theme::accent();
                    let save_btn = egui::Button::new(
                        RichText::new(save_label).strong().color(theme::text_on(accent)),
                    )
                    .fill(accent);
                    if ui.add(save_btn).clicked() {
                        save_overwrite = Some(self.editing_addon_id.is_some());
                    }

                    if self.editing_addon_id.is_some()
                        && ui
                            .button("保存副本")
                            .on_hover_text("另存为独立的自定义主题")
                            .clicked()
                    {
                        save_overwrite = Some(false);
                    }

                    let copy_tip = match self.active_tab {
                        CustomizerTab::Ui => "将界面主题 TOML 定义复制到剪贴板",
                        CustomizerTab::Script => "将脚本编辑器主题 TOML 定义复制到剪贴板",
                    };
                    if ui.button("复制 TOML").on_hover_text(copy_tip).clicked() {
                        copy_toml_requested = true;
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Cancel").clicked() {
                            cancel_requested = true;
                        }
                        if ui
                            .add_enabled(self.dirty, egui::Button::new("重置"))
                            .on_hover_text("将未保存的调整还原为初始预设")
                            .clicked()
                        {
                            reset_requested = true;
                        }
                    });
                });
            });

        // Apply deferred actions outside window closure.
        if let Some(preset_id) = switch_preset {
            self.switch_base_preset(&preset_id);
            ctx.request_repaint();
        } else if ui_changed {
            self.dirty = true;
            super::preview_ui_theme(&self.draft);
            ctx.request_repaint();
        }

        if let Some(preset_id) = switch_script_preset {
            self.switch_script_preset(&preset_id);
            ctx.request_repaint();
        } else if script_changed {
            self.script_customized = true;
            self.dirty = true;
            super::preview_script_theme(&self.script_draft);
            ctx.request_repaint();
        }

        if copy_toml_requested {
            match self.active_tab {
                CustomizerTab::Ui => {
                    ctx.copy_text(self.draft.to_toml());
                    self.status = Some((false, "已复制界面主题 TOML 到剪贴板。".into()));
                }
                CustomizerTab::Script => {
                    ctx.copy_text(self.script_draft.to_toml());
                    self.status = Some((false, "已复制脚本编辑器主题 TOML 到剪贴板。".into()));
                }
            }
        }

        if reset_requested {
            match self.active_tab {
                CustomizerTab::Ui => {
                    self.draft = self.baseline.clone();
                    super::preview_ui_theme(&self.draft);
                }
                CustomizerTab::Script => {
                    self.script_draft = self.script_baseline.clone();
                    super::preview_script_theme(&self.script_draft);
                }
            }
            self.hex_edits.clear();
            self.dirty = self.draft != self.baseline || self.script_draft != self.script_baseline;
            self.status = Some((false, "将当前标签页的更改重置为初始预设。".into()));
            ctx.request_repaint();
        }

        if let Some(overwrite) = save_overwrite {
            let target_id = if overwrite {
                self.editing_addon_id.as_deref()
            } else {
                None
            };
            let script_opt = self.script_customized.then_some(&self.script_draft);
            match super::save_custom_ui_theme(&self.draft, script_opt, target_id) {
                Ok((addon_id, theme_id)) => {
                    self.draft.id = theme_id.clone();
                    self.baseline = self.draft.clone();
                    self.base_preset_id = theme_id.clone();
                    if self.script_customized {
                        self.script_draft.id = theme_id.clone();
                        self.script_draft.name = self.draft.name.trim().to_string();
                        self.script_baseline = self.script_draft.clone();
                        self.script_base_preset_id = theme_id;
                    }
                    self.editing_addon_id = Some(addon_id);
                    self.dirty = false;
                    let scope = if self.script_customized {
                        "界面与脚本编辑器主题"
                    } else {
                        "UI theme"
                    };
                    self.status = Some((
                        false,
                        format!("已保存并激活 {scope} \"{}\".", self.draft.name.trim()),
                    ));
                    ctx.request_repaint();
                }
                Err(err) => {
                    self.status = Some((true, err));
                }
            }
        }

        if cancel_requested || !open {
            if self.dirty {
                super::restore_active_ui_theme();
                ctx.request_repaint();
            }
            self.open = false;
            self.initialized = false;
        } else {
            self.open = open;
        }
    }

    // ------------------------------------------------------------------ Tab 1: UI Theme

    fn draw_ui_tab_body(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;

        if self.draw_quick_palette(ui) {
            changed = true;
        }

        ui.add_space(8.0);
        egui::CollapsingHeader::new(RichText::new("表面与边框").strong())
            .id_salt("tc_sec_surfaces")
            .default_open(true)
            .show(ui, |ui| {
                if self.ui_color_row(ui, "bg", "窗口背景", "外层视口与停靠背景", |t| &mut t.bg, |t| t.bg) { changed = true; }
                if self.ui_color_row(ui, "panel", "面板表面", "主面板与模态背景", |t| &mut t.panel, |t| t.panel) { changed = true; }
                if self.ui_color_row(ui, "panel_dark", "面板标题 / 凹陷", "分区标题、侧栏与凹陷区域", |t| &mut t.panel_dark, |t| t.panel_dark) { changed = true; }
                if self.ui_color_row(ui, "panel_alt", "输入与按钮填充", "文本框、按钮与次要表面", |t| &mut t.panel_alt, |t| t.panel_alt) { changed = true; }
                if self.ui_color_row(ui, "menu_bar", "菜单与工具栏", "顶部菜单栏与功能区边框", |t| &mut t.menu_bar, |t| t.menu_bar) { changed = true; }
                if self.ui_color_row(ui, "active_tab", "活动标签 / 已切换", "选中的停靠标签与按下的工具栏按钮", |t| &mut t.active_tab, |t| t.active_tab) { changed = true; }
                if self.ui_color_row(ui, "faint_bg", "条纹行填充", "表格与树的交替行", |t| &mut t.faint_bg, |t| t.faint_bg) { changed = true; }
                if self.ui_color_row(ui, "hover_bg", "悬停高亮", "悬停的行、标签与菜单项", |t| &mut t.hover_bg, |t| t.hover_bg) { changed = true; }
                if self.ui_color_row(ui, "divider", "边框与分隔线", "面板边框、描边与分隔线", |t| &mut t.divider, |t| t.divider) { changed = true; }
            });

        egui::CollapsingHeader::new(RichText::new("文字与强调色").strong())
            .id_salt("tc_sec_text_accents")
            .default_open(true)
            .show(ui, |ui| {
                if self.ui_color_row(ui, "text", "主要文字", "主界面文字、图标与输出打印", |t| &mut t.text, |t| t.text) { changed = true; }
                if self.ui_color_row(ui, "text_dim", "次要文字", "提示、说明与弱化图标", |t| &mut t.text_dim, |t| t.text_dim) { changed = true; }
                if self.ui_color_row(ui, "accent", "主强调色", "主要操作按钮与高亮", |t| &mut t.accent, |t| t.accent) { changed = true; }
                if self.ui_color_row(ui, "on_accent", "强调色上的文字", "绘制在强调色填充上的文字/图标", |t| &mut t.on_accent, |t| t.on_accent) { changed = true; }
                if self.ui_color_row(ui, "select", "选择强调色", "焦点环、开关与活动指示器", |t| &mut t.select, |t| t.select) { changed = true; }
                if self.ui_color_row(ui, "select_bg", "选择填充", "选中的资源管理器行与列表项", |t| &mut t.select_bg, |t| t.select_bg) { changed = true; }
                if self.ui_color_row(ui, "selection_text", "选择文字", "选中行内文字", |t| &mut t.selection_text, |t| t.selection_text) { changed = true; }
                if self.ui_color_row(ui, "hover_3d", "3D 悬停轮廓", "视口悬停高亮颜色", |t| &mut t.hover_3d, |t| t.hover_3d) { changed = true; }
            });

        egui::CollapsingHeader::new(RichText::new("状态与语义").strong())
            .id_salt("tc_sec_semantic")
            .default_open(false)
            .show(ui, |ui| {
                if self.ui_color_row(ui, "info", "Info", "输出信息行与提示状态", |t| &mut t.info, |t| t.info) { changed = true; }
                if self.ui_color_row(ui, "success", "成功", "已保存指示与成功状态", |t| &mut t.success, |t| t.success) { changed = true; }
                if self.ui_color_row(ui, "warn", "警告", "输出警告、脚本波浪线与警告徽章", |t| &mut t.warn, |t| t.warn) { changed = true; }
                if self.ui_color_row(ui, "error", "错误", "输出错误、脚本波浪线与破坏性操作", |t| &mut t.error, |t| t.error) { changed = true; }
            });

        egui::CollapsingHeader::new(RichText::new("Toasts").strong())
            .id_salt("tc_sec_toasts")
            .default_open(false)
            .show(ui, |ui| {
                if self.ui_color_row(ui, "toast_bg", "提示背景", "浮动通知背景", |t| &mut t.toast_bg, |t| t.toast_bg) { changed = true; }
                if self.ui_color_row(ui, "toast_text", "提示文字", "浮动通知文字", |t| &mut t.toast_text, |t| t.toast_text) { changed = true; }
                if self.ui_color_row(ui, "toast_action", "提示操作", "通知链接/操作颜色", |t| &mut t.toast_action, |t| t.toast_action) { changed = true; }
                if self.ui_color_row(ui, "toast_border", "提示边框", "通知描边颜色", |t| &mut t.toast_border, |t| t.toast_border) { changed = true; }
            });

        egui::CollapsingHeader::new(RichText::new("设备模拟器").strong())
            .id_salt("tc_sec_device")
            .default_open(false)
            .show(ui, |ui| {
                if self.ui_color_row(ui, "device_bar_bg", "模拟器栏", "顶部设备栏背景", |t| &mut t.device_bar_bg, |t| t.device_bar_bg) { changed = true; }
                if self.ui_color_row(ui, "device_pill_bg", "设备胶囊", "设备选择胶囊填充", |t| &mut t.device_pill_bg, |t| t.device_pill_bg) { changed = true; }
                if self.ui_color_row(ui, "device_pill_open_bg", "打开胶囊填充", "打开设备选择胶囊填充", |t| &mut t.device_pill_open_bg, |t| t.device_pill_open_bg) { changed = true; }
                if self.ui_color_row(ui, "device_chip_bg", "Size Chip", "分辨率胶囊背景", |t| &mut t.device_chip_bg, |t| t.device_chip_bg) { changed = true; }
                if self.ui_color_row(ui, "device_frame_body", "边框主体", "设备边框黑色机身", |t| &mut t.device_frame_body, |t| t.device_frame_body) { changed = true; }
                if self.ui_color_row(ui, "device_frame_body_grey", "边框主体（灰）", "设备边框深灰机身", |t| &mut t.device_frame_body_grey, |t| t.device_frame_body_grey) { changed = true; }
                if self.ui_color_row(ui, "device_side_button", "侧边按钮", "硬件侧键颜色", |t| &mut t.device_side_button, |t| t.device_side_button) { changed = true; }
                if self.ui_color_row(ui, "device_bezel_feature", "边框特征", "摄像头/扬声器刘海细节", |t| &mut t.device_bezel_feature, |t| t.device_bezel_feature) { changed = true; }
            });

        egui::CollapsingHeader::new(RichText::new("布局与形状").strong())
            .id_salt("tc_sec_metrics")
            .default_open(false)
            .show(ui, |ui| {
                if self.draw_metrics(ui) {
                    changed = true;
                }
            });

        changed
    }

    // ------------------------------------------------------------------ Tab 2: Script Editor

    fn draw_script_tab_body(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;

        egui::CollapsingHeader::new(RichText::new("语法标记").strong())
            .id_salt("tc_sc_tokens")
            .default_open(true)
            .show(ui, |ui| {
                if self.token_row(ui, "st_plain", "普通文字", "标识符与默认代码文字", |s| &mut s.tokens.plain, |s| s.tokens.plain) { changed = true; }
                if self.token_row(ui, "st_keyword", "Keywords", "local, function, if, then, return, end", |s| &mut s.tokens.keyword, |s| s.tokens.keyword) { changed = true; }
                if self.token_row(ui, "st_bool_nil", "布尔与 nil", "true, false, nil", |s| &mut s.tokens.bool_nil, |s| s.tokens.bool_nil) { changed = true; }
                if self.token_row(ui, "st_type_kw", "类型关键字", "type, export, typeof", |s| &mut s.tokens.type_keyword, |s| s.tokens.type_keyword) { changed = true; }
                if self.token_row(ui, "st_type_ann", "类型注解", "string, number, boolean, custom types", |s| &mut s.tokens.type_annotation, |s| s.tokens.type_annotation) { changed = true; }
                if self.token_row(ui, "st_global", "Globals", "game, workspace, script, math, task", |s| &mut s.tokens.global, |s| s.tokens.global) { changed = true; }
                if self.token_row(ui, "st_fn_call", "函数调用", "函数声明与调用", |s| &mut s.tokens.function_call, |s| s.tokens.function_call) { changed = true; }
                if self.token_row(ui, "st_method", "方法调用", "冒号方法调用，如 :GetService()", |s| &mut s.tokens.method_call, |s| s.tokens.method_call) { changed = true; }
                if self.token_row(ui, "st_prop", "Properties", "点号访问的字段与属性", |s| &mut s.tokens.property, |s| s.tokens.property) { changed = true; }
                if self.token_row(ui, "st_self", "self", "self 参数", |s| &mut s.tokens.self_var, |s| s.tokens.self_var) { changed = true; }
                if self.token_row(ui, "st_string", "Strings", "引号字符串与插值字符串", |s| &mut s.tokens.string, |s| s.tokens.string) { changed = true; }
                if self.token_row(ui, "st_str_esc", "字符串转义", "转义序列，如 \\n 与 \\t", |s| &mut s.tokens.string_escape, |s| s.tokens.string_escape) { changed = true; }
                if self.token_row(ui, "st_number", "Numbers", "数字字面量", |s| &mut s.tokens.number, |s| s.tokens.number) { changed = true; }
                if self.token_row(ui, "st_comment", "Comments", "行注释与块注释", |s| &mut s.tokens.comment, |s| s.tokens.comment) { changed = true; }
                if self.token_row(ui, "st_operator", "Operators", "+, -, ==, ~=, .., ::", |s| &mut s.tokens.operator, |s| s.tokens.operator) { changed = true; }
                if self.token_row(ui, "st_bracket", "Brackets", "(), {}, []", |s| &mut s.tokens.bracket, |s| s.tokens.bracket) { changed = true; }
            });

        egui::CollapsingHeader::new(RichText::new("编辑器表面与边框").strong())
            .id_salt("tc_sc_chrome")
            .default_open(true)
            .show(ui, |ui| {
                if self.script_color_row(ui, "sc_bg", "编辑器背景", "主代码画布背景", |s| &mut s.chrome.background, |s| s.chrome.background) { changed = true; }
                if self.script_color_row(ui, "sc_gbg", "装订线背景", "行号装订线背景", |s| &mut s.chrome.gutter_bg, |s| s.chrome.gutter_bg) { changed = true; }
                if self.script_color_row(ui, "sc_gfg", "行号", "非活动行号文字", |s| &mut s.chrome.gutter_fg, |s| s.chrome.gutter_fg) { changed = true; }
                if self.script_color_row(ui, "sc_gact", "活动行号", "当前行号文字", |s| &mut s.chrome.gutter_active_fg, |s| s.chrome.gutter_active_fg) { changed = true; }
                if self.script_color_row(ui, "sc_line", "活动行填充", "光标行后高亮", |s| &mut s.chrome.active_line_bg, |s| s.chrome.active_line_bg) { changed = true; }
                if self.script_color_row(ui, "sc_ind", "缩进参考线", "垂直缩进参考线", |s| &mut s.chrome.indent_guide, |s| s.chrome.indent_guide) { changed = true; }
                if self.script_color_row(ui, "sc_inda", "活动缩进参考线", "当前作用域缩进参考线", |s| &mut s.chrome.indent_guide_active, |s| s.chrome.indent_guide_active) { changed = true; }
                if self.script_color_row(ui, "sc_brk", "括号匹配", "匹配括号高亮", |s| &mut s.chrome.bracket_match_bg, |s| s.chrome.bracket_match_bg) { changed = true; }
                if self.script_color_row(ui, "sc_find", "搜索匹配", "脚本内查找匹配高亮", |s| &mut s.chrome.search_match_bg, |s| s.chrome.search_match_bg) { changed = true; }
                if self.script_color_row(ui, "sc_finda", "活动搜索匹配", "当前选中的搜索匹配", |s| &mut s.chrome.search_active_bg, |s| s.chrome.search_active_bg) { changed = true; }
                if self.script_color_row(ui, "sc_derr", "错误高亮", "错误范围背景色", |s| &mut s.chrome.diag_error_bg, |s| s.chrome.diag_error_bg) { changed = true; }
                if self.script_color_row(ui, "sc_dwrn", "警告高亮", "警告范围背景色", |s| &mut s.chrome.diag_warn_bg, |s| s.chrome.diag_warn_bg) { changed = true; }
                if self.script_color_row(ui, "sc_dadd", "差异：新增", "新增行装订线标记", |s| &mut s.chrome.diff_added, |s| s.chrome.diff_added) { changed = true; }
                if self.script_color_row(ui, "sc_dmod", "差异：修改", "修改行装订线标记", |s| &mut s.chrome.diff_modified, |s| s.chrome.diff_modified) { changed = true; }
                if self.script_color_row(ui, "sc_drem", "差异：删除", "删除行装订线标记", |s| &mut s.chrome.diff_removed, |s| s.chrome.diff_removed) { changed = true; }
                if self.script_color_row(ui, "sc_thmb", "总览滑块", "迷你图 / 总览滚动条滑块", |s| &mut s.chrome.overview_thumb, |s| s.chrome.overview_thumb) { changed = true; }
                if self.script_color_row(ui, "sc_cr", "总览光标", "迷你图 / 总览光标标记", |s| &mut s.chrome.overview_caret, |s| s.chrome.overview_caret) { changed = true; }
            });

        egui::CollapsingHeader::new(RichText::new("自动完成弹层").strong())
            .id_salt("tc_sc_ac")
            .default_open(false)
            .show(ui, |ui| {
                if self.script_color_row(ui, "ac_bg", "菜单背景", "自动完成弹层表面", |s| &mut s.autocomplete.menu_bg, |s| s.autocomplete.menu_bg) { changed = true; }
                if self.script_color_row(ui, "ac_sel", "选中行", "高亮补全行填充", |s| &mut s.autocomplete.selected_bg, |s| s.autocomplete.selected_bg) { changed = true; }
                if self.script_color_row(ui, "ac_pri", "主要文字", "补全标签文字", |s| &mut s.autocomplete.primary_text, |s| s.autocomplete.primary_text) { changed = true; }
                if self.script_color_row(ui, "ac_sec", "次要文字", "补全详情/类型文字", |s| &mut s.autocomplete.secondary_text, |s| s.autocomplete.secondary_text) { changed = true; }
                if self.script_color_row(ui, "ac_selt", "选中文字", "选中补全行上的文字", |s| &mut s.autocomplete.selected_text, |s| s.autocomplete.selected_text) { changed = true; }
                if self.script_color_row(ui, "ac_kw", "徽章：关键字", "关键字项图标颜色", |s| &mut s.autocomplete.kind_keyword, |s| s.autocomplete.kind_keyword) { changed = true; }
                if self.script_color_row(ui, "ac_loc", "徽章：局部", "局部变量图标颜色", |s| &mut s.autocomplete.kind_local, |s| s.autocomplete.kind_local) { changed = true; }
                if self.script_color_row(ui, "ac_fn", "徽章：函数", "函数图标颜色", |s| &mut s.autocomplete.kind_function, |s| s.autocomplete.kind_function) { changed = true; }
                if self.script_color_row(ui, "ac_mth", "徽章：方法", "方法图标颜色", |s| &mut s.autocomplete.kind_method, |s| s.autocomplete.kind_method) { changed = true; }
                if self.script_color_row(ui, "ac_prp", "徽章：属性", "属性图标颜色", |s| &mut s.autocomplete.kind_property, |s| s.autocomplete.kind_property) { changed = true; }
                if self.script_color_row(ui, "ac_evt", "徽章：事件", "事件图标颜色", |s| &mut s.autocomplete.kind_event, |s| s.autocomplete.kind_event) { changed = true; }
                if self.script_color_row(ui, "ac_svc", "徽章：服务", "服务图标颜色", |s| &mut s.autocomplete.kind_service, |s| s.autocomplete.kind_service) { changed = true; }
                if self.script_color_row(ui, "ac_cls", "徽章：类", "类图标颜色", |s| &mut s.autocomplete.kind_class, |s| s.autocomplete.kind_class) { changed = true; }
                if self.script_color_row(ui, "ac_enm", "徽章：枚举", "枚举图标颜色", |s| &mut s.autocomplete.kind_enum, |s| s.autocomplete.kind_enum) { changed = true; }
                if self.script_color_row(ui, "ac_typ", "徽章：类型", "类型图标颜色", |s| &mut s.autocomplete.kind_type, |s| s.autocomplete.kind_type) { changed = true; }
                if self.script_color_row(ui, "ac_snp", "徽章：片段", "代码片段图标颜色", |s| &mut s.autocomplete.kind_snippet, |s| s.autocomplete.kind_snippet) { changed = true; }
            });

        changed
    }

    // ------------------------------------------------------------------ Shared row helpers

    fn draw_quick_palette(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        egui::Frame::new()
            .fill(theme::panel_dark())
            .stroke(Stroke::new(1.0, theme::divider()))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("快速调色板").strong().size(12.5));
                ui.label(
                    RichText::new("选择强调色或基础表面，一键协调整个主题。")
                        .small()
                        .color(theme::text_dim()),
                );
                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                    ui.label(RichText::new("Accents").small().color(theme::text_dim()));
                    for (name, [r, g, b]) in QUICK_ACCENTS {
                        let col = Color32::from_rgb(*r, *g, *b);
                        let is_cur = self.draft.accent == Rgba::rgb(*r, *g, *b);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                        ui.painter().rect_filled(rect, 9.0, col);
                        if is_cur {
                            ui.painter().rect_stroke(
                                rect.expand(1.5),
                                10.5,
                                Stroke::new(1.5, theme::text()),
                                StrokeKind::Outside,
                            );
                        } else if resp.hovered() {
                            ui.painter().rect_stroke(
                                rect.expand(1.0),
                                10.0,
                                Stroke::new(1.0, theme::text_dim()),
                                StrokeKind::Outside,
                            );
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if resp.on_hover_text(*name).clicked() {
                            apply_harmonized_accent(&mut self.draft, Rgba::rgb(*r, *g, *b));
                            self.hex_edits.clear();
                            changed = true;
                        }
                    }
                });

                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 4.0);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let mut c = rgba_to_color32(self.draft.accent);
                        if ui.color_edit_button_srgba(&mut c).changed() {
                            apply_harmonized_accent(&mut self.draft, color32_to_rgba(c));
                            self.hex_edits.clear();
                            changed = true;
                        }
                        ui.label(RichText::new("强调").small())
                            .on_hover_text("自动更新强调色、选择、焦点与对比文字");
                    });

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let mut c = rgba_to_color32(self.draft.panel);
                        if ui.color_edit_button_srgba(&mut c).changed() {
                            apply_harmonized_surfaces(&mut self.draft, color32_to_rgba(c));
                            self.hex_edits.clear();
                            changed = true;
                        }
                        ui.label(RichText::new("Surface").small())
                            .on_hover_text("自动推导面板、标题栏、标签、悬停与分隔线");
                    });

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let mut c = rgba_to_color32(self.draft.text);
                        if ui.color_edit_button_srgba(&mut c).changed() {
                            apply_harmonized_text(&mut self.draft, color32_to_rgba(c));
                            self.hex_edits.clear();
                            changed = true;
                        }
                        ui.label(RichText::new("文字").small())
                            .on_hover_text("自动更新主要文字、弱化文字与提示文字");
                    });
                });
            });
        changed
    }

    fn ui_color_row(
        &mut self,
        ui: &mut egui::Ui,
        key: &'static str,
        label: &str,
        hint: &str,
        get_mut: impl Fn(&mut UiTheme) -> &mut Rgba,
        get_base: impl Fn(&UiTheme) -> Rgba,
    ) -> bool {
        let base_val = get_base(&self.baseline);
        let cur_val = *get_mut(&mut self.draft);
        let mut next = cur_val;
        let changed = draw_rgba_row(ui, &mut self.hex_edits, key, label, hint, &mut next, base_val);
        if changed {
            *get_mut(&mut self.draft) = next;
        }
        changed
    }

    fn script_color_row(
        &mut self,
        ui: &mut egui::Ui,
        key: &'static str,
        label: &str,
        hint: &str,
        get_mut: impl Fn(&mut ScriptTheme) -> &mut Rgba,
        get_base: impl Fn(&ScriptTheme) -> Rgba,
    ) -> bool {
        let base_val = get_base(&self.script_baseline);
        let cur_val = *get_mut(&mut self.script_draft);
        let mut next = cur_val;
        let changed = draw_rgba_row(ui, &mut self.hex_edits, key, label, hint, &mut next, base_val);
        if changed {
            *get_mut(&mut self.script_draft) = next;
        }
        changed
    }

    fn token_row(
        &mut self,
        ui: &mut egui::Ui,
        key: &'static str,
        label: &str,
        hint: &str,
        get_mut: impl Fn(&mut ScriptTheme) -> &mut TokenStyle,
        get_base: impl Fn(&ScriptTheme) -> TokenStyle,
    ) -> bool {
        let mut changed = false;
        let base_val = get_base(&self.script_baseline);
        let cur_val = *get_mut(&mut self.script_draft);
        let is_modified = cur_val != base_val;

        ui.horizontal(|ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).small()).on_hover_text(hint);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Reset button
                if is_modified {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::click());
                    let icon_col = if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        theme::text()
                    } else {
                        theme::text_dim()
                    };
                    ti::paint(ui.painter(), r.shrink(1.5), "rotate-2", icon_col);
                    if resp
                        .on_hover_text(format!("重置为 {}", base_val.color.to_hex()))
                        .clicked()
                    {
                        *get_mut(&mut self.script_draft) = base_val;
                        self.hex_edits.remove(key);
                        changed = true;
                    }
                } else {
                    ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
                }

                // Italic / Bold toggles
                let st = get_mut(&mut self.script_draft);
                if ui
                    .selectable_label(st.italic, RichText::new("I").small().italics())
                    .on_hover_text("Italic")
                    .clicked()
                {
                    st.italic = !st.italic;
                    changed = true;
                }
                if ui
                    .selectable_label(st.bold, RichText::new("B").small().strong())
                    .on_hover_text("Bold")
                    .clicked()
                {
                    st.bold = !st.bold;
                    changed = true;
                }

                // Hex input
                let hex_str = self
                    .hex_edits
                    .entry(key)
                    .or_insert_with(|| st.color.to_hex());
                let hex_resp = ui.add(
                    egui::TextEdit::singleline(hex_str)
                        .font(FontId::monospace(11.0))
                        .desired_width(68.0),
                );
                if hex_resp.changed() {
                    if let Ok(parsed) = Rgba::parse_hex(hex_str) {
                        st.color = parsed;
                        changed = true;
                    }
                } else if hex_resp.lost_focus() {
                    *hex_str = st.color.to_hex();
                }

                // Swatch picker
                let mut col = rgba_to_color32(st.color);
                if ui.color_edit_button_srgba(&mut col).changed() {
                    let next = color32_to_rgba(col);
                    st.color = next;
                    self.hex_edits.insert(key, next.to_hex());
                    changed = true;
                }
            });
        });

        changed
    }

    fn draw_metrics(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        egui::Grid::new("tc_metrics_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new("窗口圆角").small());
                if ui
                    .add(egui::Slider::new(&mut self.draft.corner_radius_window, 0..=24).suffix(" px"))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("部件圆角").small());
                if ui
                    .add(egui::Slider::new(&mut self.draft.corner_radius_widget, 0..=16).suffix(" px"))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("项目间距 X").small());
                if ui
                    .add(egui::Slider::new(&mut self.draft.item_spacing[0], 0.0..=20.0).step_by(0.5).suffix(" px"))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("项目间距 Y").small());
                if ui
                    .add(egui::Slider::new(&mut self.draft.item_spacing[1], 0.0..=20.0).step_by(0.5).suffix(" px"))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("按钮内边距 X").small());
                if ui
                    .add(egui::Slider::new(&mut self.draft.button_padding[0], 0.0..=20.0).step_by(0.5).suffix(" px"))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("按钮内边距 Y").small());
                if ui
                    .add(egui::Slider::new(&mut self.draft.button_padding[1], 0.0..=14.0).step_by(0.5).suffix(" px"))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("标签栏高度").small());
                if ui
                    .add(egui::Slider::new(&mut self.draft.tab_bar_height, 16.0..=40.0).step_by(1.0).suffix(" px"))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("停靠分隔条").small());
                if ui
                    .add(egui::Slider::new(&mut self.draft.dock_separator_width, 1.0..=8.0).step_by(0.5).suffix(" px"))
                    .changed()
                {
                    changed = true;
                }
                ui.end_row();
            });
        changed
    }
}

fn draw_rgba_row(
    ui: &mut egui::Ui,
    hex_edits: &mut HashMap<&'static str, String>,
    key: &'static str,
    label: &str,
    hint: &str,
    val: &mut Rgba,
    base_val: Rgba,
) -> bool {
    let mut changed = false;
    let is_modified = *val != base_val;

    ui.horizontal(|ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(label).small()).on_hover_text(hint);

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if is_modified {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::click());
                let icon_col = if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    theme::text()
                } else {
                    theme::text_dim()
                };
                ti::paint(ui.painter(), r.shrink(1.5), "rotate-2", icon_col);
                if resp
                    .on_hover_text(format!("重置为 {}", base_val.to_hex()))
                    .clicked()
                {
                    *val = base_val;
                    hex_edits.remove(key);
                    changed = true;
                }
            } else {
                ui.allocate_exact_size(Vec2::new(16.0, 16.0), Sense::hover());
            }

            let hex_str = hex_edits.entry(key).or_insert_with(|| val.to_hex());
            let hex_resp = ui.add(
                egui::TextEdit::singleline(hex_str)
                    .font(FontId::monospace(11.0))
                    .desired_width(68.0),
            );
            if hex_resp.changed() {
                if let Ok(parsed) = Rgba::parse_hex(hex_str) {
                    *val = parsed;
                    changed = true;
                }
            } else if hex_resp.lost_focus() {
                *hex_str = val.to_hex();
            }

            let mut col = rgba_to_color32(*val);
            if ui.color_edit_button_srgba(&mut col).changed() {
                let next = color32_to_rgba(col);
                *val = next;
                hex_edits.insert(key, next.to_hex());
                changed = true;
            }
        });
    });

    changed
}

/// Compact multi-surface live preview inside the UI Theme tab header.
fn draw_mini_preview(ui: &mut egui::Ui, t: &UiTheme) {
    let w = ui.available_width().max(220.0);
    let h = 64.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter();

    let win_r = (t.corner_radius_window as f32).min(12.0);
    let wid_r = (t.corner_radius_widget as f32).min(8.0);
    let bg = rgba_to_color32(t.bg);
    let panel = rgba_to_color32(t.panel);
    let panel_dark = rgba_to_color32(t.panel_dark);
    let panel_alt = rgba_to_color32(t.panel_alt);
    let menu_bar = rgba_to_color32(t.menu_bar);
    let active_tab = rgba_to_color32(t.active_tab);
    let divider = rgba_to_color32(t.divider);
    let text = rgba_to_color32(t.text);
    let text_dim = rgba_to_color32(t.text_dim);
    let accent = rgba_to_color32(t.accent);
    let on_accent = rgba_to_color32(t.on_accent);
    let select = rgba_to_color32(t.select);
    let select_bg = rgba_to_color32(t.select_bg);
    let sel_text = rgba_to_color32(t.selection_text);

    p.rect_filled(rect, win_r, bg);
    p.rect_stroke(rect, win_r, Stroke::new(1.0, divider), StrokeKind::Inside);

    let bar = Rect::from_min_max(rect.min, Pos2::new(rect.max.x, rect.min.y + 18.0));
    p.rect_filled(
        bar,
        CornerRadius {
            nw: win_r as u8,
            ne: win_r as u8,
            sw: 0,
            se: 0,
        },
        menu_bar,
    );
    let tab_r = Rect::from_min_size(Pos2::new(bar.min.x + 8.0, bar.min.y + 3.0), Vec2::new(56.0, 15.0));
    p.rect_filled(tab_r, wid_r, active_tab);
    p.text(tab_r.center(), Align2::CENTER_CENTER, "Home", FontId::proportional(9.5), text);
    p.text(
        Pos2::new(tab_r.max.x + 12.0, bar.center().y),
        Align2::LEFT_CENTER,
        "Model",
        FontId::proportional(9.5),
        text_dim,
    );

    for (i, c) in [t.info, t.success, t.warn, t.error].iter().enumerate() {
        p.circle_filled(
            Pos2::new(bar.max.x - 10.0 - i as f32 * 10.0, bar.center().y),
            3.0,
            rgba_to_color32(*c),
        );
    }

    let body = Rect::from_min_max(Pos2::new(rect.min.x + 1.0, bar.max.y), Pos2::new(rect.max.x - 1.0, rect.max.y - 1.0));
    let side_w = (w * 0.34).min(130.0);
    let side = Rect::from_min_max(body.min, Pos2::new(body.min.x + side_w, body.max.y));
    let main = Rect::from_min_max(Pos2::new(side.max.x + 1.0, body.min.y), body.max);
    p.rect_filled(side, 0.0, panel_dark);
    p.rect_filled(main, 0.0, panel);
    p.line_segment([Pos2::new(side.max.x + 0.5, body.min.y), Pos2::new(side.max.x + 0.5, body.max.y)], Stroke::new(1.0, divider));

    let sel_row = Rect::from_min_size(Pos2::new(side.min.x + 4.0, side.min.y + 5.0), Vec2::new(side.width() - 8.0, 15.0));
    p.rect_filled(sel_row, wid_r, select_bg);
    p.rect_filled(Rect::from_min_size(sel_row.min, Vec2::new(2.0, sel_row.height())), 1.0, select);
    p.text(
        Pos2::new(sel_row.min.x + 6.0, sel_row.center().y),
        Align2::LEFT_CENTER,
        "Workspace",
        FontId::proportional(9.5),
        sel_text,
    );
    p.text(
        Pos2::new(side.min.x + 10.0, sel_row.max.y + 9.0),
        Align2::LEFT_CENTER,
        "Lighting",
        FontId::proportional(9.5),
        text_dim,
    );

    let field = Rect::from_min_size(Pos2::new(main.min.x + 8.0, main.min.y + 10.0), Vec2::new((main.width() - 78.0).max(50.0), 22.0));
    p.rect_filled(field, wid_r, panel_alt);
    p.rect_stroke(field, wid_r, Stroke::new(1.0, divider), StrokeKind::Inside);
    p.text(
        Pos2::new(field.min.x + 6.0, field.center().y),
        Align2::LEFT_CENTER,
        "预览",
        FontId::proportional(10.0),
        text,
    );

    let btn = Rect::from_min_size(Pos2::new(field.max.x + 6.0, field.min.y), Vec2::new(56.0, 22.0));
    p.rect_filled(btn, wid_r, accent);
    p.text(btn.center(), Align2::CENTER_CENTER, "Play", FontId::proportional(10.0), on_accent);
}

/// Live tokenized Luau syntax preview inside the Script Editor tab header.
fn draw_script_preview(ui: &mut egui::Ui, st: &ScriptTheme) {
    let resolved = crate::script_editor::ResolvedScriptTheme::from_addon(st);
    let font = FontId::monospace(11.0);
    let line_h = ui.fonts_mut(|f| f.row_height(&font)).max(14.0);
    let lines: Vec<&str> = LUAU_PREVIEW_SNIPPET.lines().collect();
    let pad_y = 6.0;
    let h = lines.len() as f32 * line_h + pad_y * 2.0;
    let w = ui.available_width().max(240.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter_at(rect);

    let gutter_w = 28.0;
    let gutter_rect = Rect::from_min_max(rect.min, Pos2::new(rect.min.x + gutter_w, rect.max.y));
    let code_rect = Rect::from_min_max(Pos2::new(gutter_rect.max.x, rect.min.y), rect.max);

    p.rect_filled(rect, 4.0, resolved.background);
    p.rect_filled(
        gutter_rect,
        CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 },
        resolved.gutter_bg,
    );

    // Active line highlight on line 5 (0-indexed: 4)
    let active_idx = 4usize;
    let active_y = rect.min.y + pad_y + active_idx as f32 * line_h;
    p.rect_filled(
        Rect::from_min_size(Pos2::new(code_rect.min.x, active_y), Vec2::new(code_rect.width() - 1.0, line_h)),
        0.0,
        resolved.decor.active_line_bg,
    );

    // Line numbers
    for i in 0..lines.len() {
        let y = rect.min.y + pad_y + i as f32 * line_h;
        let col = if i == active_idx {
            resolved.gutter_active_fg
        } else {
            resolved.gutter_fg
        };
        p.text(
            Pos2::new(gutter_rect.max.x - 6.0, y + line_h * 0.5),
            Align2::RIGHT_CENTER,
            (i + 1).to_string(),
            font.clone(),
            col,
        );
    }

    // Highlighted Luau code
    let job = crate::script_editor::highlight_with_theme(
        LUAU_PREVIEW_SNIPPET,
        &[],
        None,
        &[],
        None,
        font,
        &resolved,
    );
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    p.galley(Pos2::new(code_rect.min.x + 8.0, rect.min.y + pad_y), galley, Color32::TRANSPARENT);

    p.rect_stroke(rect, 4.0, Stroke::new(1.0, theme::divider()), StrokeKind::Inside);
}

// ------------------------------------------------------------------ Color harmony helpers

fn color32_to_rgba(c: Color32) -> Rgba {
    Rgba(c.to_srgba_unmultiplied())
}

fn mix_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| -> u8 { ((x as f32) * (1.0 - t) + (y as f32) * t).round().clamp(0.0, 255.0) as u8 };
    Rgba::rgba(
        lerp(a.0[0], b.0[0]),
        lerp(a.0[1], b.0[1]),
        lerp(a.0[2], b.0[2]),
        lerp(a.0[3], b.0[3]),
    )
}

fn best_text_on(bg: Rgba) -> Rgba {
    let white = Rgba::rgb(255, 255, 255);
    let dark = Rgba::rgb(18, 20, 24);
    if contrast_ratio(white, bg) >= contrast_ratio(dark, bg) {
        white
    } else {
        dark
    }
}

/// Syncs Script Editor chrome & autocomplete surfaces from the current UI Theme draft.
fn sync_script_chrome_from_ui(script: &mut ScriptTheme, ui: &UiTheme) {
    script.appearance = ui.appearance;
    script.chrome.background = ui.panel;
    script.chrome.gutter_bg = ui.panel_dark;
    script.chrome.gutter_fg = ui.text_dim;
    script.chrome.gutter_active_fg = ui.text;
    script.chrome.active_line_bg = Rgba::rgba(ui.hover_bg.0[0], ui.hover_bg.0[1], ui.hover_bg.0[2], 96);
    script.chrome.indent_guide = Rgba::rgba(ui.divider.0[0], ui.divider.0[1], ui.divider.0[2], 128);
    script.chrome.indent_guide_active = Rgba::rgba(ui.select.0[0], ui.select.0[1], ui.select.0[2], 140);
    script.chrome.bracket_match_bg = Rgba::rgba(ui.select_bg.0[0], ui.select_bg.0[1], ui.select_bg.0[2], 150);
    script.chrome.search_match_bg = Rgba::rgba(ui.warn.0[0], ui.warn.0[1], ui.warn.0[2], 70);
    script.chrome.search_active_bg = Rgba::rgba(ui.accent.0[0], ui.accent.0[1], ui.accent.0[2], 120);
    script.chrome.diag_error_bg = Rgba::rgba(ui.error.0[0], ui.error.0[1], ui.error.0[2], 48);
    script.chrome.diag_warn_bg = Rgba::rgba(ui.warn.0[0], ui.warn.0[1], ui.warn.0[2], 44);
    script.chrome.diff_added = ui.success;
    script.chrome.diff_modified = ui.select;
    script.chrome.diff_removed = ui.error;
    script.chrome.overview_thumb = Rgba::rgba(ui.text_dim.0[0], ui.text_dim.0[1], ui.text_dim.0[2], 120);
    script.chrome.overview_caret = ui.select;

    script.autocomplete.menu_bg = ui.panel_dark;
    script.autocomplete.selected_bg = ui.select_bg;
    script.autocomplete.primary_text = ui.text;
    script.autocomplete.secondary_text = ui.text_dim;
    script.autocomplete.selected_text = ui.selection_text;
}

/// Harmoniously updates accent, selection, focus, 3D hover, toast action, and
/// contrasting text colors from a single chosen accent color.
fn apply_harmonized_accent(draft: &mut UiTheme, accent: Rgba) {
    draft.accent = accent;
    draft.select = match draft.appearance {
        Appearance::Dark => mix_rgba(accent, Rgba::rgb(255, 255, 255), 0.14),
        Appearance::Light => mix_rgba(accent, Rgba::rgb(0, 0, 0), 0.08),
    };
    draft.select_bg = match draft.appearance {
        Appearance::Dark => mix_rgba(draft.panel, accent, 0.34),
        Appearance::Light => mix_rgba(draft.panel, accent, 0.22),
    };
    draft.hover_3d = mix_rgba(accent, Rgba::rgb(255, 255, 255), 0.45);
    draft.on_accent = best_text_on(accent);
    draft.selection_text = best_text_on(draft.select_bg);
    draft.toast_action = if contrast_ratio(draft.select, draft.toast_bg)
        >= contrast_ratio(draft.accent, draft.toast_bg)
    {
        draft.select
    } else {
        draft.accent
    };
}

/// Harmoniously derives all surface, chrome, divider, hover, and toast surface
/// tokens from a single base panel color and the current Dark/Light appearance.
fn apply_harmonized_surfaces(draft: &mut UiTheme, base: Rgba) {
    let white = Rgba::rgb(255, 255, 255);
    let black = Rgba::rgb(0, 0, 0);
    match draft.appearance {
        Appearance::Dark => {
            draft.panel = base;
            draft.bg = mix_rgba(base, black, 0.18);
            draft.panel_dark = mix_rgba(base, white, 0.04);
            draft.faint_bg = mix_rgba(base, white, 0.025);
            draft.menu_bar = mix_rgba(base, white, 0.065);
            draft.panel_alt = mix_rgba(base, white, 0.09);
            draft.hover_bg = mix_rgba(base, white, 0.10);
            draft.active_tab = mix_rgba(base, white, 0.13);
            draft.divider = mix_rgba(base, white, 0.16);
        }
        Appearance::Light => {
            draft.panel = base;
            draft.bg = mix_rgba(base, black, 0.045);
            draft.faint_bg = mix_rgba(base, black, 0.025);
            draft.menu_bar = mix_rgba(base, black, 0.05);
            draft.panel_alt = mix_rgba(base, black, 0.075);
            draft.panel_dark = mix_rgba(base, black, 0.09);
            draft.hover_bg = mix_rgba(base, black, 0.105);
            draft.active_tab = mix_rgba(base, draft.accent, 0.14);
            draft.divider = mix_rgba(base, black, 0.18);
        }
    }
    draft.toast_bg = draft.panel;
    draft.toast_border = draft.divider;
    draft.select_bg = match draft.appearance {
        Appearance::Dark => mix_rgba(draft.panel, draft.accent, 0.34),
        Appearance::Light => mix_rgba(draft.panel, draft.accent, 0.22),
    };
    draft.selection_text = best_text_on(draft.select_bg);
}

/// Updates primary text, muted text, and toast text from a single text color.
fn apply_harmonized_text(draft: &mut UiTheme, text: Rgba) {
    draft.text = text;
    draft.text_dim = mix_rgba(text, draft.panel, 0.44);
    draft.toast_text = text;
}
