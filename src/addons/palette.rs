//! Fuzzy-searchable Command Palette (`View > Command Palette…`, `F1` / `Ctrl+Shift+K`).
//!
//! Unifies curated built-in Studio commands, active programmable addon commands
//! (`rustudio.commands.register`), and dockable addon panels in a single
//! keyboard-driven floating modal.

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Key, Layout, Margin, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Vec2,
};
use rustudio_engine::{theme, ti};

use super::host::{RegisteredCommand, RegisteredPanel};
use crate::shortcuts::ShortcutBindings;
use crate::studio_ui::shortcut_label;

/// Action executed when the user picks an item in the Command Palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteAction {
    /// Dispatch via `Editor::ui_action(ctx, id)`.
    BuiltinUi(&'static str),
    /// Dispatch via `Editor::run_action(id)`.
    BuiltinEditor(&'static str),
    /// Dispatch via `AddonHost::invoke_command(full_id)`.
    AddonCommand(String),
    /// Toggle dockable `Tab::Addon(full_panel_id)`.
    AddonPanel(String),
}

/// One searchable command entry displayed in the Command Palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteItem {
    pub title: String,
    pub category: String,
    pub is_addon: bool,
    pub shortcut: String,
    pub description: String,
    pub action: PaletteAction,
}

/// Curated built-in Studio commands surfaced in the Command Palette.
struct BuiltinPaletteSpec {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    editor_action: bool,
}

const BUILTIN_PALETTE_SPECS: &[BuiltinPaletteSpec] = &[
    // Addons & settings
    BuiltinPaletteSpec {
        id: "customize_theme",
        title: "自定义主题…",
        description: "实时自定义界面主题颜色与布局，或创建新主题",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "manage_addons",
        title: "管理扩展…",
        description: "浏览、安装、配置主题、资源包与可编程扩展",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "studio_settings",
        title: "Studio 设置",
        description: "打开 RusTudio 与 Studio 偏好设置",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "customize_shortcuts",
        title: "自定义快捷键",
        description: "查看并重新绑定键盘快捷键",
        editor_action: false,
    },
    // Transform tools & viewport
    BuiltinPaletteSpec {
        id: "tool_select",
        title: "工具：选择",
        description: "切换到选择工具",
        editor_action: true,
    },
    BuiltinPaletteSpec {
        id: "tool_move",
        title: "工具：移动",
        description: "切换到移动工具",
        editor_action: true,
    },
    BuiltinPaletteSpec {
        id: "tool_scale",
        title: "工具：缩放",
        description: "切换到缩放工具",
        editor_action: true,
    },
    BuiltinPaletteSpec {
        id: "tool_rotate",
        title: "工具：旋转",
        description: "切换到旋转工具",
        editor_action: true,
    },
    BuiltinPaletteSpec {
        id: "toggle_space",
        title: "切换本地 / 世界空间",
        description: "在世界与本地轴向之间切换变换手柄",
        editor_action: true,
    },
    BuiltinPaletteSpec {
        id: "focus",
        title: "聚焦所选",
        description: "将视口镜头框定到当前所选",
        editor_action: true,
    },
    BuiltinPaletteSpec {
        id: "insert_object",
        title: "插入对象…",
        description: "打开插入对象弹出层",
        editor_action: true,
    },
    // Panels
    BuiltinPaletteSpec {
        id: "panel_explorer",
        title: "面板：资源管理器",
        description: "切换资源管理器层级面板",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "panel_properties",
        title: "面板：属性",
        description: "切换属性检查器面板",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "panel_output",
        title: "面板：输出",
        description: "切换输出日志面板",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "toolbox",
        title: "面板：工具箱",
        description: "切换工具箱面板",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "asset_manager",
        title: "面板：资源管理",
        description: "切换资源管理面板",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "terrain_editor",
        title: "面板：地形编辑器",
        description: "切换地形编辑器面板",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "panel_assistant",
        title: "面板：AI 助手",
        description: "切换 AI 助手面板",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "drafts",
        title: "面板：草稿",
        description: "切换脚本草稿面板",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "panel_bytecode",
        title: "面板：字节码",
        description: "切换 Luau 字节码检查面板",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "file_sync",
        title: "面板：文件同步",
        description: "打开文件同步面板",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "microprofiler",
        title: "面板：MicroProfiler",
        description: "切换 MicroProfiler 性能窗口",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "avatar_settings",
        title: "面板：角色设置",
        description: "切换角色设置面板",
        editor_action: false,
    },
    // File & Play
    BuiltinPaletteSpec {
        id: "save",
        title: "保存场景",
        description: "保存当前场景",
        editor_action: true,
    },
    BuiltinPaletteSpec {
        id: "save_as",
        title: "场景另存为…",
        description: "将当前场景保存到新文件",
        editor_action: true,
    },
    BuiltinPaletteSpec {
        id: "open",
        title: "从文件打开场景…",
        description: "打开本地 .rbxl / .rbxlx 场景文件",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "new",
        title: "新建场景",
        description: "创建全新底板场景",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "test",
        title: "试玩（测试）",
        description: "开始本地独自试玩测试会话",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "run",
        title: "运行模拟",
        description: "运行物理与服务器脚本但不生成玩家",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "stop",
        title: "停止试玩 / 运行",
        description: "停止当前试玩会话",
        editor_action: false,
    },
    // Editing
    BuiltinPaletteSpec {
        id: "undo",
        title: "撤销",
        description: "撤销上一次文档编辑",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "redo",
        title: "重做",
        description: "重做上一次撤销的编辑",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "duplicate",
        title: "复制所选",
        description: "复制所选实例",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "group",
        title: "编组为 Model",
        description: "将所选实例编组为 Model",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "ungroup",
        title: "取消编组所选",
        description: "取消编组所选 Model 或 Folder",
        editor_action: false,
    },
    // View & Layout
    BuiltinPaletteSpec {
        id: "show_grid",
        title: "切换视口网格",
        description: "显示或隐藏 3D 地面网格",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "constraint_details",
        title: "切换约束与附件详情",
        description: "显示或隐藏 3D 附件轴向、骨骼与约束详情",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "show_welds",
        title: "切换显示焊接",
        description: "显示或隐藏 3D 焊接与关节连接器",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "draw_constraints_on_top",
        title: "切换约束绘制在最上层",
        description: "在场景几何体上绘制附件、焊接与约束操控",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "show_light_guides",
        title: "切换灯光引导",
        description: "显示或隐藏 3D 点光、聚光与表面光范围引导",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "show_ui",
        title: "切换显示 UI（StarterGui）",
        description: "显示或隐藏编辑模式 ScreenGui 叠加层与 GUI 操控",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "wireframe",
        title: "切换线框渲染",
        description: "切换 3D 线框叠加",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "full_screen",
        title: "切换视口全屏",
        description: "扩展 3D 视口以填满窗口",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "dock_all",
        title: "停靠所有窗口",
        description: "将所有弹出的面板窗口重新停靠到主窗口",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "reset_layout",
        title: "重置布局",
        description: "恢复默认 Studio 面板停靠布局",
        editor_action: false,
    },
    BuiltinPaletteSpec {
        id: "manage_plugins",
        title: "管理插件",
        description: "打开 Roblox 插件管理器",
        editor_action: false,
    },
];

/// Builds the full list of Command Palette entries combining active addon commands,
/// active addon panels, and curated built-in Studio commands.
pub fn build_palette_items(
    shortcuts: &mut ShortcutBindings,
    addon_commands: &[RegisteredCommand],
    addon_panels: &[RegisteredPanel],
) -> Vec<PaletteItem> {
    let mut items = Vec::with_capacity(
        addon_commands.len() + addon_panels.len() + BUILTIN_PALETTE_SPECS.len(),
    );

    // 1. Active addon-registered commands first so users immediately see installed extensions.
    for cmd in addon_commands {
        let sc = shortcuts.effective_addon_command_shortcut(&cmd.full_id, &cmd.shortcut);
        items.push(PaletteItem {
            title: cmd.title.clone(),
            category: cmd.category.clone(),
            is_addon: true,
            shortcut: sc,
            description: cmd.description.clone(),
            action: PaletteAction::AddonCommand(cmd.full_id.clone()),
        });
    }

    // 2. Active addon panels (toggle open/close).
    for panel in addon_panels {
        items.push(PaletteItem {
            title: format!("切换面板：{}", panel.title),
            category: panel.addon_name.clone(),
            is_addon: true,
            shortcut: String::new(),
            description: format!("打开或关闭扩展面板 {}", panel.full_id),
            action: PaletteAction::AddonPanel(panel.full_id.clone()),
        });
    }

    // 3. Curated built-in Studio commands.
    for spec in BUILTIN_PALETTE_SPECS {
        let sc = shortcuts.effective_shortcut(spec.id);
        items.push(PaletteItem {
            title: spec.title.to_string(),
            category: "Built-in".to_string(),
            is_addon: false,
            shortcut: sc,
            description: spec.description.to_string(),
            action: if spec.editor_action {
                PaletteAction::BuiltinEditor(spec.id)
            } else {
                PaletteAction::BuiltinUi(spec.id)
            },
        });
    }

    items
}

/// Computes a fuzzy/substring match score for `query` against `item`.
/// Higher scores rank earlier; `None` means no match.
pub fn score_item(query: &str, item: &PaletteItem) -> Option<i32> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Some(if item.is_addon { 10 } else { 0 });
    }

    let title_l = item.title.to_ascii_lowercase();
    let cat_l = item.category.to_ascii_lowercase();
    let desc_l = item.description.to_ascii_lowercase();

    // 1. Exact title match.
    if title_l == q {
        return Some(10_000);
    }
    // 2. Prefix match on title.
    if title_l.starts_with(&q) {
        return Some(5_000 - (title_l.len() as i32));
    }
    // 3. Contiguous substring match on title (word-boundary bonus).
    if let Some(pos) = title_l.find(&q) {
        let boundary_bonus = if pos == 0
            || !title_l.as_bytes()[pos - 1].is_ascii_alphanumeric()
        {
            600
        } else {
            0
        };
        return Some(3_000 + boundary_bonus - (pos as i32 * 8) - (title_l.len() as i32));
    }
    // 4. Multi-word token match across title + category + description.
    let combined = format!("{cat_l} {title_l} {desc_l}");
    let tokens: Vec<&str> = q.split_whitespace().collect();
    if tokens.len() > 1 && tokens.iter().all(|tok| combined.contains(tok)) {
        let title_hits = tokens.iter().filter(|tok| title_l.contains(**tok)).count() as i32;
        return Some(2_000 + title_hits * 200 - (title_l.len() as i32));
    }
    // 5. Substring match on category or description.
    if cat_l.contains(&q) {
        return Some(1_600 - (title_l.len() as i32));
    }
    if desc_l.contains(&q) {
        return Some(1_200 - (title_l.len() as i32));
    }
    // 6. Fuzzy ordered subsequence match on title, then combined.
    if let Some(sub) = fuzzy_subsequence_score(&q, &title_l) {
        return Some(800 + sub);
    }
    if let Some(sub) = fuzzy_subsequence_score(&q, &combined) {
        return Some(300 + sub);
    }
    None
}

fn fuzzy_subsequence_score(needle: &str, haystack: &str) -> Option<i32> {
    let mut score = 0i32;
    let mut h_iter = haystack.char_indices().peekable();
    let mut prev_pos: Option<usize> = None;
    let mut first_pos: Option<usize> = None;

    for nc in needle.chars().filter(|c| !c.is_whitespace()) {
        let mut found = None;
        for (idx, hc) in h_iter.by_ref() {
            if hc == nc {
                found = Some(idx);
                break;
            }
        }
        let pos = found?;
        if first_pos.is_none() {
            first_pos = Some(pos);
        }
        if let Some(prev) = prev_pos {
            if pos == prev + 1 {
                score += 24;
            } else {
                score -= ((pos - prev).min(40)) as i32;
            }
        }
        if pos == 0 || !haystack.as_bytes()[pos - 1].is_ascii_alphanumeric() {
            score += 18;
        }
        prev_pos = Some(pos);
    }

    if let (Some(first), Some(last)) = (first_pos, prev_pos) {
        let span = (last - first) as i32;
        score -= span.min(120);
    }
    Some(score)
}

/// Filters and ranks `items` by `query`, returning sorted indices into `items`.
pub fn filter_and_rank(items: &[PaletteItem], query: &str) -> Vec<usize> {
    let mut scored: Vec<(i32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| score_item(query, item).map(|s| (s, idx)))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, idx)| idx).collect()
}

/// Transient UI state for the Command Palette floating modal.
#[derive(Default)]
pub struct CommandPalette {
    pub open: bool,
    pub query: String,
    selected: usize,
    just_opened: bool,
}

impl CommandPalette {
    pub fn open_palette(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.just_opened = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.just_opened = false;
    }

    pub fn toggle(&mut self) {
        if self.open {
            self.close();
        } else {
            self.open_palette();
        }
    }

    /// Renders the floating Command Palette modal when open and returns the
    /// selected [`PaletteAction`] if the user invoked one.
    pub fn show(&mut self, ctx: &egui::Context, items: &[PaletteItem]) -> Option<PaletteAction> {
        if !self.open {
            return None;
        }

        let ranked = filter_and_rank(items, &self.query);
        if ranked.is_empty() {
            self.selected = 0;
        } else if self.selected >= ranked.len() {
            self.selected = ranked.len() - 1;
        }

        // Handle modal navigation keys before the TextEdit consumes them.
        let mut invoke_selected = false;
        let mut close_requested = false;
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, Key::Escape) {
                close_requested = true;
            }
            if !ranked.is_empty() {
                if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                    self.selected = (self.selected + 1) % ranked.len();
                }
                if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                    self.selected = if self.selected == 0 {
                        ranked.len() - 1
                    } else {
                        self.selected - 1
                    };
                }
                if i.consume_key(egui::Modifiers::NONE, Key::Enter) {
                    invoke_selected = true;
                }
            }
        });

        if close_requested {
            self.close();
            return None;
        }
        if invoke_selected {
            let chosen = ranked.get(self.selected).map(|&idx| items[idx].action.clone());
            self.close();
            return chosen;
        }

        let screen = ctx.content_rect();
        let palette_w = (screen.width() - 32.0).clamp(320.0, 560.0);
        let top_y = (screen.min.y + 56.0).min(screen.center().y - 120.0).max(screen.min.y + 16.0);
        let anchor_pos = Pos2::new(screen.center().x - palette_w * 0.5, top_y);

        // Subtle backdrop click-to-dismiss layer behind the palette.
        egui::Area::new(egui::Id::new("command_palette_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (_, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(screen, 0.0, Color32::from_black_alpha(72));
                if resp.clicked() {
                    close_requested = true;
                }
            });

        let mut chosen_action: Option<PaletteAction> = None;
        let search_id = egui::Id::new("command_palette_search_input");

        egui::Area::new(egui::Id::new("command_palette_modal"))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor_pos)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::panel())
                    .stroke(Stroke::new(1.0, theme::divider()))
                    .corner_radius(CornerRadius::same(6))
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_black_alpha(110),
                    })
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(palette_w - 16.0);

                        // Search bar row.
                        ui.horizontal(|ui| {
                            let (icon_r, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            ti::paint(ui.painter(), icon_r, "search", theme::text_dim());

                            let prev_q = self.query.clone();
                            let edit_resp = ui.add(
                                egui::TextEdit::singleline(&mut self.query)
                                    .id(search_id)
                                    .hint_text("输入命令或搜索扩展…")
                                    .frame(egui::Frame::NONE)
                                    .desired_width(ui.available_width() - 56.0),
                            );
                            if self.just_opened {
                                edit_resp.request_focus();
                                self.just_opened = false;
                            }
                            if self.query != prev_q {
                                self.selected = 0;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("{}", ranked.len()))
                                        .small()
                                        .color(theme::text_dim()),
                                );
                            });
                        });

                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        if ranked.is_empty() {
                            ui.add_space(12.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("无匹配的命令")
                                        .italics()
                                        .color(theme::text_dim()),
                                );
                            });
                            ui.add_space(12.0);
                        } else {
                            let max_h = (screen.height() - 180.0).clamp(160.0, 340.0);
                            egui::ScrollArea::vertical()
                                .id_salt("command_palette_results")
                                .max_height(max_h)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    for (row_idx, &item_idx) in ranked.iter().enumerate() {
                                        let item = &items[item_idx];
                                        let is_sel = row_idx == self.selected;
                                        let row_h = if item.description.is_empty() {
                                            30.0
                                        } else {
                                            42.0
                                        };
                                        let (rect, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), row_h),
                                            Sense::click(),
                                        );

                                        if resp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        let bg = if is_sel {
                                            theme::select_bg()
                                        } else if resp.hovered() {
                                            theme::hover_bg()
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        ui.painter().rect_filled(rect, 4.0, bg);
                                        if is_sel {
                                            let bar = Rect::from_min_size(
                                                Pos2::new(rect.min.x, rect.min.y + 4.0),
                                                Vec2::new(2.5, rect.height() - 8.0),
                                            );
                                            ui.painter().rect_filled(bar, 1.5, theme::select());
                                        }

                                        // Right-aligned shortcut badge (if bound).
                                        let mut right_x = rect.max.x - 8.0;
                                        if !item.shortcut.is_empty() {
                                            let sc_text = shortcut_label(&item.shortcut).into_owned();
                                            let sc_font = FontId::monospace(10.5);
                                            let tw = ui.fonts_mut(|f| {
                                                f.layout_no_wrap(
                                                    sc_text.clone(),
                                                    sc_font.clone(),
                                                    theme::text_dim(),
                                                )
                                                .size()
                                                .x
                                            });
                                            let badge_w = tw + 10.0;
                                            let badge_r = Rect::from_min_size(
                                                Pos2::new(
                                                    right_x - badge_w,
                                                    rect.min.y + 6.0,
                                                ),
                                                Vec2::new(badge_w, 18.0),
                                            );
                                            ui.painter().rect_filled(
                                                badge_r,
                                                3.0,
                                                theme::panel_dark(),
                                            );
                                            ui.painter().rect_stroke(
                                                badge_r,
                                                3.0,
                                                Stroke::new(0.75, theme::divider()),
                                                StrokeKind::Inside,
                                            );
                                            ui.painter().text(
                                                badge_r.center(),
                                                Align2::CENTER_CENTER,
                                                sc_text,
                                                sc_font,
                                                theme::text_dim(),
                                            );
                                            right_x = badge_r.min.x - 8.0;
                                        }

                                        // Category pill (`Built-in` vs Addon name).
                                        let pill_col = if item.is_addon {
                                            theme::accent()
                                        } else {
                                            theme::text_dim()
                                        };
                                        let pill_font = FontId::proportional(10.0);
                                        let pill_tw = ui.fonts_mut(|f| {
                                            f.layout_no_wrap(
                                                item.category.clone(),
                                                pill_font.clone(),
                                                pill_col,
                                            )
                                            .size()
                                            .x
                                        });
                                        let pill_w = (pill_tw + 10.0).min(120.0);
                                        let pill_r = Rect::from_min_size(
                                            Pos2::new(rect.min.x + 8.0, rect.min.y + 6.0),
                                            Vec2::new(pill_w, 17.0),
                                        );
                                        ui.painter().rect_filled(
                                            pill_r,
                                            3.0,
                                            pill_col.gamma_multiply(0.16),
                                        );
                                        ui.painter().rect_stroke(
                                            pill_r,
                                            3.0,
                                            Stroke::new(0.75, pill_col.gamma_multiply(0.45)),
                                            StrokeKind::Inside,
                                        );
                                        ui.painter_at(pill_r).text(
                                            pill_r.center(),
                                            Align2::CENTER_CENTER,
                                            &item.category,
                                            pill_font,
                                            pill_col,
                                        );

                                        // Title & optional description.
                                        let text_left = pill_r.max.x + 8.0;
                                        let text_clip = Rect::from_min_max(
                                            Pos2::new(text_left, rect.min.y),
                                            Pos2::new(right_x.max(text_left + 16.0), rect.max.y),
                                        );
                                        let title_col = if is_sel
                                            && theme::appearance()
                                                == rustudio_engine::theme::Appearance::Dark
                                        {
                                            theme::selection_text()
                                        } else {
                                            theme::text()
                                        };
                                        ui.painter_at(text_clip).text(
                                            Pos2::new(text_left, rect.min.y + 14.5),
                                            Align2::LEFT_CENTER,
                                            &item.title,
                                            FontId::proportional(12.5),
                                            title_col,
                                        );
                                        if !item.description.is_empty() {
                                            ui.painter_at(text_clip).text(
                                                Pos2::new(text_left, rect.min.y + 31.0),
                                                Align2::LEFT_CENTER,
                                                &item.description,
                                                FontId::proportional(10.5),
                                                theme::text_dim(),
                                            );
                                        }

                                        if is_sel {
                                            resp.scroll_to_me(None);
                                        }
                                        if resp.clicked() {
                                            chosen_action = Some(item.action.clone());
                                        }
                                    }
                                });
                        }

                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("上下导航 · Enter 运行 · Esc 关闭")
                                    .small()
                                    .color(theme::text_dim()),
                            );
                        });
                    });
            });

        if close_requested {
            self.close();
            return None;
        }
        if chosen_action.is_some() {
            self.close();
        }
        chosen_action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_items() -> Vec<PaletteItem> {
        vec![
            PaletteItem {
                title: "管理扩展…".into(),
                category: "Built-in".into(),
                is_addon: false,
                shortcut: String::new(),
                description: "浏览并安装扩展".into(),
                action: PaletteAction::BuiltinUi("manage_addons"),
            },
            PaletteItem {
                title: "生成地形噪声".into(),
                category: "地形工具包".into(),
                is_addon: true,
                shortcut: "Alt+Shift+T".into(),
                description: "程序化高度图工具".into(),
                action: PaletteAction::AddonCommand("acme.terrain:noise".into()),
            },
            PaletteItem {
                title: "面板：资源管理器".into(),
                category: "Built-in".into(),
                is_addon: false,
                shortcut: "Alt+X".into(),
                description: "切换资源管理器层级面板".into(),
                action: PaletteAction::BuiltinUi("panel_explorer"),
            },
            PaletteItem {
                title: "格式化文档".into(),
                category: "StyLua".into(),
                is_addon: true,
                shortcut: String::new(),
                description: "格式化当前 Luau 缓冲区".into(),
                action: PaletteAction::AddonCommand("acme.stylua:format".into()),
            },
        ]
    }

    #[test]
    fn fuzzy_and_substring_ranking_matches_titles_categories_and_subsequences() {
        let items = sample_items();

        // Empty query keeps all items with addon entries prioritized.
        let all = filter_and_rank(&items, "");
        assert_eq!(all.len(), 4);
        assert!(items[all[0]].is_addon);

        // Prefix match beats everything.
        let m = filter_and_rank(&items, "manage");
        assert_eq!(m, vec![0]);

        // Fuzzy subsequence ("gtn" -> Generate Terrain Noise).
        let fuzzy = filter_and_rank(&items, "gtn");
        assert_eq!(fuzzy.first().copied(), Some(1));

        // Category match ("stylua" -> Format Document).
        let by_cat = filter_and_rank(&items, "stylua");
        assert_eq!(by_cat, vec![3]);

        // Unmatched query returns empty.
        assert!(filter_and_rank(&items, "zzzznotacommand").is_empty());
    }
}
