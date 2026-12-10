//! Studio's window chrome, matched to an offline Studio (references in
//! checks/ui/studio): the menu bar (File, Edit, View, Plugins, Test, Window,
//! Help with Studio's items, order and shortcuts), the top row (run type,
//! Play / Pause / Stop on the left, the ribbon tabs in the middle, the
//! account at the right) and the ribbon tabs (Home, Model, Avatar, UI,
//! Script, Plugins). What rustudio can't do yet is shown disabled, never
//! left out or faked. Names and icons are rustudio's own (Tabler, crates/rustudio-engine/src/ti.rs).
//!
//! This file: the state and the menus' contents; studio_actions.rs: what
//! each item does; studio_ribbon.rs: the top row and the ribbon.

use std::collections::HashSet;
use std::path::PathBuf;

use egui::{Key, KeyboardShortcut, Modifiers};

use crate::app::Tab;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RibbonTab {
    Home,
    Model,
    Avatar,
    Ui,
    Script,
    Plugins,
}

impl RibbonTab {
    pub const ALL: [RibbonTab; 6] = [
        RibbonTab::Home,
        RibbonTab::Model,
        RibbonTab::Avatar,
        RibbonTab::Ui,
        RibbonTab::Script,
        RibbonTab::Plugins,
    ];
    pub fn label(self) -> &'static str {
        match self {
            RibbonTab::Home => "主页",
            RibbonTab::Model => "模型",
            RibbonTab::Avatar => "角色",
            RibbonTab::Ui => "UI",
            RibbonTab::Script => "脚本",
            RibbonTab::Plugins => "插件",
        }
    }
}

/// Studio's test drop-down: what the Play button starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunType {
    Test,
    TestHere,
    Run,
    ServerClients,
}

impl RunType {
    pub const ALL: [RunType; 4] = [RunType::Test, RunType::TestHere, RunType::Run, RunType::ServerClients];
    pub fn label(self) -> &'static str {
        match self {
            RunType::Test => "测试",
            RunType::TestHere => "在此处测试",
            RunType::Run => "运行",
            RunType::ServerClients => "服务器和客户端",
        }
    }
    /// Server & Clients needs several client processes: not in rustudio yet.
    pub fn available(self) -> bool {
        self != RunType::ServerClients
    }
}

/// The Insert Object popup (Explorer row "+", Window > Insert Object).
pub struct InsertPopup {
    pub parent: rbx_dom_weak::types::Ref,
    pub at: egui::Pos2,
    pub query: String,
    pub opened_frame: u64,
}

pub struct UiState {
    pub tab: RibbonTab,
    pub run_type: RunType,
    /// Dock panels to open / close at the end of the frame (None = toggle).
    pub panel_requests: Vec<(Tab, Option<bool>)>,
    /// Panels open in the dock last frame (their menu checkmarks).
    pub panels_open: HashSet<&'static str>,
    /// Pop out / dock back / move between panel windows, done at the end
    /// of the frame (src/panels.rs).
    pub dock_moves: Vec<crate::panels::DockMove>,
    /// Main-window tabs in a floating window inside it (their pop-out
    /// button docks them back).
    pub floating_tabs: Vec<Tab>,
    /// The panel windows last frame: key and tabs (menus and the self-test).
    pub popped: Vec<(String, Vec<Tab>)>,
    /// The tabs in the 3D view's tab group last frame.
    pub viewport_group: Vec<Tab>,
    /// Another tab (a script) was in front of the 3D view last frame.
    pub viewport_hidden: bool,
    /// How the panel windows were shown last frame (`Immediate`: real OS
    /// windows; `EmbeddedWindow`: the backend can't, so inside the main one).
    pub popped_class: Option<egui::ViewportClass>,
    pub zoom: f32,
    pub show_gui: bool,
    pub show_core_gui: bool,
    /// The saved Core UI choice while `--show-core-ui` / `--no-core-ui`
    /// overrides it for this run, so the override isn't written back to the
    /// layout. A toggle in the session drops it.
    pub show_core_gui_saved: Option<bool>,
    pub show_view_selector: bool,
    /// View > Play Fills the Screen: a played game alone over the window
    /// (RustudioApp::play_fills_screen); on by default on a phone or
    /// tablet, RUSTUDIO_PLAY_FULL=1 / 0 sets it.
    pub play_full: bool,
    pub grid_size: f32,
    pub about: bool,
    /// View > GPU Driver (src/graphics_settings.rs).
    pub graphics_settings: bool,
    /// File > Studio Settings (src/studio_settings.rs).
    pub studio_settings: crate::studio_settings::Dialog,
    pub insert_popup: Option<InsertPopup>,
    pub recent: Vec<PathBuf>,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            tab: RibbonTab::Home,
            run_type: RunType::Test,
            panel_requests: Vec::new(),
            panels_open: HashSet::new(),
            dock_moves: Vec::new(),
            floating_tabs: Vec::new(),
            popped: Vec::new(),
            viewport_group: Vec::new(),
            viewport_hidden: false,
            popped_class: None,
            zoom: 1.0,
            show_gui: true,
            show_core_gui: true,
            show_core_gui_saved: None,
            show_view_selector: true,
            play_full: match std::env::var("RUSTUDIO_PLAY_FULL").ok().as_deref() {
                Some("0") => false,
                Some(_) => true,
                None => cfg!(target_os = "android"),
            },
            grid_size: rustudio_core::mech::GRID_SPACING,
            about: false,
            graphics_settings: false,
            studio_settings: Default::default(),
            insert_popup: None,
            recent: load_recent(),
        }
    }
}

fn recent_file() -> PathBuf {
    let base = rustudio_core::paths::config();
    base.join("rustudio").join("recent.txt")
}

fn load_recent() -> Vec<PathBuf> {
    std::fs::read_to_string(recent_file())
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .take(10)
        .collect()
}

/// Remembers an opened file or folder for File > Recent (newest first).
/// Test runs (RUSTUDIO_NO_RECENT; the harness sets it) don't.
pub fn remember_recent(ui: &mut UiState, p: &std::path::Path) {
    if std::env::var_os("RUSTUDIO_NO_RECENT").is_some() {
        return;
    }
    let p = p.to_path_buf();
    ui.recent.retain(|r| *r != p);
    ui.recent.insert(0, p);
    ui.recent.truncate(10);
    save_recent(ui);
}

/// Writes File > Recent (the Start Page's Remove from Recent too).
pub fn save_recent(ui: &UiState) {
    if std::env::var_os("RUSTUDIO_NO_RECENT").is_some() {
        return;
    }
    let f = recent_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let text: String = ui.recent.iter().map(|p| format!("{}\n", p.display())).collect();
    let _ = std::fs::write(f, text);
}

/// A menu entry: (label, shortcut, action), a separator, or a submenu.
pub enum M {
    I(&'static str, &'static str, &'static str),
    S,
    Sub(&'static str, &'static [M]),
}
use M::{Sub, I, S};

pub const FILE: &[M] = &[
    I("新建", "Ctrl+N", "new"),
    I("从文件打开", "Ctrl+O", "open"),
    I("从 Roblox 打开", "Ctrl+Shift+O", "open_roblox"),
    I("打开文件夹…", "", "open_folder"),
    I("另存为项目文件夹…", "", "export_project"),
    I("项目设置…", "", "project_settings"),
    Sub("最近", &[]),
    S,
    I("关闭场景", "Ctrl+F4", "close_place"),
    S,
    I("导入", "Ctrl+M", "import_3d"),
    I("导入 Roblox 模型", "", "import_model"),
    I("导出为 .obj", "", "export_obj"),
    I("导出为 glTF", "", "export_gltf"),
    S,
    I("保存到文件", "", "save"),
    I("另存为文件", "Ctrl+Shift+S", "save_as"),
    I("保存到 Roblox", "", "save_roblox"),
    I("另存到 Roblox", "", "save_roblox_as"),
    S,
    I("发布", "Alt+P", "publish"),
    I("另存发布", "", "publish_as"),
    I("管理受众", "", "manage_audience"),
    S,
    I("体验设置", "", "experience_settings"),
    I("角色设置", "", "avatar_settings"),
    I("打开配置", "", "open_configs"),
    S,
    I("Studio 设置", "Alt+S", "studio_settings"),
    I("测试功能", "", "beta_features"),
    I("自定义快捷键", "", "customize_shortcuts"),
    S,
    I("打开自动保存", "", "auto_saves"),
    S,
    I("关于 rustudio", "", "about"),
    I("重启 rustudio", "", "restart"),
    S,
    I("退出", "", "exit"),
];

pub const EDIT: &[M] = &[
    I("撤销", "Ctrl+Z", "undo"),
    I("重做", "Ctrl+Y", "redo"),
    S,
    I("剪切", "Ctrl+X", "cut"),
    I("复制", "Ctrl+C", "copy"),
    I("粘贴", "Ctrl+V", "paste"),
    I("粘贴到…", "Ctrl+Shift+V", "paste_into"),
    I("粘贴到原始位置", "", "paste_original"),
    I("粘贴到原始位置（到…）", "", "paste_into_original"),
    I("复制副本", "Ctrl+D", "duplicate"),
    I("删除", "Del", "delete"),
    S,
    Sub("编组", &[I("编组为 Model", "Ctrl+G", "group"), I("编组为 Folder", "Ctrl+Alt+G", "group_folder")]),
    I("取消编组", "Ctrl+U", "ungroup"),
    Sub("锁定", &[I("锁定所选", "Alt+L", "lock"), I("锁定工具", "", "lock_tool")]),
    I("全部解锁", "", "unlock_all"),
    Sub("锚定", &[I("锚定所选", "Alt+A", "anchor"), I("锚定工具", "", "anchor_tool")]),
    I("全选", "Ctrl+A", "select_all"),
    S,
    I("转换为 Package", "", "convert_package"),
    I("获取最新 Package", "", "latest_package"),
    S,
    I("保存为默认实例", "", "default_instance"),
    S,
    I("格式化文档", "", "format_document"),
    I("格式化所选", "Alt+Shift+F", "format_selection"),
    I("增加缩进", "Ctrl+]", "indent"),
    I("减少缩进", "Ctrl+[", "unindent"),
];

pub const VIEW: &[M] = &[
    I("放大", "Ctrl+=", "zoom_in"),
    I("缩小", "Ctrl+-", "zoom_out"),
    I("全屏", "F11", "full_screen"),
    I("播放时铺满屏幕", "", "play_full"),
    // Which adapter and driver draw the 3D view; on Android the Mesa
    // driver switch (src/graphics_settings.rs). The quality settings are
    // File > Studio Settings > rustudio > Performance.
    I("GPU 驱动…", "", "graphics_settings"),
    S,
    I("显示视图选择器", "", "view_selector"),
    I("显示风向", "", "wind_direction"),
    Sub("显示网格", &[
        I("显示网格", "Alt+G", "show_grid"),
        I("2 格", "", "grid_2"),
        I("4 格", "", "grid_4"),
        I("16 格", "", "grid_16"),
    ]),
    I("显示网格材质", "", "grid_material"),
    I("显示线框渲染", "", "wireframe"),
    I("显示 UI", "", "show_ui"),
    I("显示核心 UI", "", "show_core_ui"),
    S,
    I("显示焊接", "Alt+W", "show_welds"),
    I("显示约束详情", "Alt+D", "constraint_details"),
    S,
    I("展开脚本折叠", "Ctrl+E", "expand_folds"),
    I("折叠脚本折叠", "Ctrl+Shift+E", "collapse_folds"),
    I("切换注释", "Ctrl+/", "toggle_comment"),
    S,
    I("截图", "", "screenshot"),
    I("MicroProfiler", "Ctrl+F6", "microprofiler"),
    S,
    I("静音", "", "mute"),
];

pub const PLUGINS: &[M] = &[
    I("管理插件", "", "manage_plugins"),
    I("插件文件夹", "", "plugins_folder"),
    S,
    I("保存为本地插件", "", "save_local_plugin"),
    I("发布为插件", "", "publish_plugin"),
];

pub const TEST: &[M] = &[
    Sub("开始测试会话", &[
        I("测试", "F5", "test"),
        I("在此处测试", "", "test_here"),
        I("运行", "F8", "run"),
        I("服务器与客户端", "F7", "server_clients"),
        I("团队测试", "", "team_test"),
    ]),
    S,
    I("设备模拟器", "", "device_simulator"),
    I("手柄模拟器", "", "controller_emulator"),
    I("玩家模拟器", "", "player_emulator"),
    I("事件模拟器", "", "event_emulator"),
    I("力可视化", "", "force_visualization"),
    S,
    Sub("调试错误", &[
        I("从不", "", "break_never"),
        I("未处理异常时", "", "break_unhandled"),
        I("所有异常时", "", "break_all"),
    ]),
    I("重新加载脚本", "Ctrl+R", "reload_script"),
    S,
    I("切换客户端/服务器视图", "", "toggle_client_server"),
    I("显示客户端视口", "", "client_viewport"),
    I("显示/隐藏服务器视口", "", "server_viewport"),
    I("添加客户端", "", "add_clients"),
    S,
    I("暂停", "", "pause"),
    I("暂停客户端/服务器", "", "pause_side"),
    S,
    I("停止", "Shift+F5", "stop"),
    I("结束会话", "", "end_session"),
    I("退出客户端", "", "exit_client"),
];

pub const WINDOW: &[M] = &[
    I("工具箱", "", "toolbox"),
    I("文件同步", "", "file_sync"),
    I("属性", "", "panel_properties"),
    I("资源管理器", "Alt+X", "panel_explorer"),
    I("输出", "", "panel_output"),
    I("活动历史", "", "activity_history"),
    I("资源管理", "", "asset_manager"),
    I("插入对象", "", "insert_object"),
    S,
    Sub("3D", &[
        I("对齐", "", "align"),
        I("碰撞组", "", "collision_groups"),
        I("材质", "", "material_manager"),
        I("材质生成器", "", "material_generator"),
        I("地形", "", "terrain_editor"),
    ]),
    Sub("角色", &[I("剪辑编辑器", "", "clip_editor"), I("配饰", "", "accessory_editor"), I("设置", "", "avatar_setup")]),
    Sub("音频", &[I("查看声音", "", "audio_discovery")]),
    Sub("UI 与 2D", &[
        I("样式编辑器", "", "style_editor"),
        I("九宫格编辑器", "", "nine_slice_editor"),
        I("Path2D 编辑器", "", "path_editor"),
        I("纹理查看器", "", "texture_viewer"),
    ]),
    Sub("协作", &[I("实时协作者", "", "live_collaborators"), I("邀请协作者", "", "invite_collaborators")]),
    Sub("调试", &[I("断点", "", "breakpoints"), I("调用堆栈", "", "call_stack"), I("监视", "", "watch")]),
    Sub("本地化", &[I("本地化工具", "", "localization_tools")]),
    Sub("性能摘要", &[
        I("性能诊断", "", "perf_diagnostics"),
        I("MicroProfiler", "Ctrl+F6", "microprofiler"),
        I("网络摘要", "Ctrl+Shift+F3", "net_summary"),
        I("性能摘要", "Ctrl+Shift+F5", "perf_summary"),
        I("物理", "Ctrl+Shift+F4", "physics_stats"),
        I("渲染", "Ctrl+Shift+F2", "render_stats"),
        I("统计", "Ctrl+Shift+F1", "stats"),
        I("场景分析", "", "scene_analysis"),
    ]),
    Sub("脚本", &[
        I("命令栏", "", "command_bar"),
        I("草稿", "", "drafts"),
        I("在场景中查找", "", "find_in_place"),
        I("对象浏览器", "", "object_browser"),
        I("分析", "", "script_analysis"),
        I("脚本活动", "", "script_activity"),
        I("运行脚本", "", "run_script"),
        I("标签编辑器", "", "tag_editor"),
        I("任务调度器", "", "task_scheduler"),
    ]),
    S,
    I("停靠所有窗口", "", "dock_all"),
    I("重置布局", "", "reset_layout"),
];

pub const HELP: &[M] = &[
    I("文档", "", "documentation"),
    I("教程", "", "tutorials"),
    I("开发者论坛", "", "developer_forum"),
    S,
    I("开始 Studio 导览", "", "studio_tour"),
    S,
    I(if cfg!(target_os = "android") { "复制日志到下载" } else { "打开日志文件夹" }, "", "logs_folder"),
];

pub const MENUS: &[(&str, &[M])] = &[
    ("文件", FILE),
    ("编辑", EDIT),
    ("视图", VIEW),
    ("插件", PLUGINS),
    ("测试", TEST),
    ("窗口", WINDOW),
    ("帮助", HELP),
];

/// A shortcut as this system writes it. The tables use Studio's Windows
/// names, and "Ctrl" is the command key (egui's COMMAND): on macOS
/// "Ctrl+Shift+S" shows as "⇧⌘S" and "Alt+P" as "Option+P", in Apple modifier
/// order, like Studio for Mac; elsewhere unchanged.
pub fn shortcut_label(s: &str) -> std::borrow::Cow<'_, str> {
    if !cfg!(target_os = "macos") || s.is_empty() {
        return s.into();
    }
    mac_shortcut_label(s).into()
}

fn mac_shortcut_label(s: &str) -> String {
    let parts: Vec<&str> = s.split('+').collect();
    let (key, mods) = (parts[parts.len() - 1], &parts[..parts.len() - 1]);
    let mut out = String::new();
    for (name, sym) in [("Alt", "Option+"), ("Shift", "⇧"), ("Ctrl", "⌘")] {
        if mods.contains(&name) {
            out.push_str(sym);
        }
    }
    out.push_str(match key {
        "Del" => "Delete",
        k => k,
    });
    out
}

/// Shortcut text ("Ctrl+Shift+V", "Alt+P", "F5", "Del") → egui shortcut.
pub fn parse_shortcut(s: &str) -> Option<KeyboardShortcut> {
    if s.is_empty() {
        return None;
    }
    let parts: Vec<&str> = s.split('+').collect();
    let (key, mods) = (parts.last().copied().unwrap_or(""), &parts[..parts.len() - 1]);
    let mut m = Modifiers::NONE;
    for p in mods {
        match *p {
            "Ctrl" => m = m | Modifiers::COMMAND,
            "Shift" => m = m | Modifiers::SHIFT,
            "Alt" => m = m | Modifiers::ALT,
            _ => return None,
        }
    }
    let k = match key {
        "Del" => Key::Delete,
        "=" => Key::Equals,
        "-" => Key::Minus,
        "/" => Key::Slash,
        "]" => Key::CloseBracket,
        "[" => Key::OpenBracket,
        other => Key::from_name(other)?,
    };
    Some(KeyboardShortcut::new(m, k))
}

/// Every (shortcut, action) in the menus, most modifiers first (so
/// Ctrl+Shift+V is taken before Ctrl+V). The menus are a static table, so
/// this is worked out once (it was parsed every frame).
pub fn menu_shortcuts() -> &'static [(KeyboardShortcut, &'static str)] {
    static ALL: std::sync::OnceLock<Vec<(KeyboardShortcut, &'static str)>> = std::sync::OnceLock::new();
    ALL.get_or_init(build_menu_shortcuts)
}

fn build_menu_shortcuts() -> Vec<(KeyboardShortcut, &'static str)> {
    fn walk(items: &'static [M], out: &mut Vec<(KeyboardShortcut, &'static str)>) {
        for m in items {
            match m {
                I(_, sc, a) => {
                    if let Some(k) = parse_shortcut(sc) {
                        out.push((k, a));
                    }
                }
                Sub(_, items) => walk(items, out),
                S => {}
            }
        }
    }
    let mut out = Vec::new();
    for (_, items) in MENUS {
        walk(items, &mut out);
    }
    // An action listed in two menus (MicroProfiler: View and Window) binds once.
    let mut seen = Vec::new();
    out.retain(|(k, a)| {
        let dup = seen.contains(&(*k, *a));
        seen.push((*k, *a));
        !dup
    });
    out.sort_by_key(|(k, _)| {
        std::cmp::Reverse(k.modifiers.command as u8 + k.modifiers.shift as u8 + k.modifiers.alt as u8)
    });
    out
}

pub fn menu_rect_key(title: &str) -> &'static str {
    match title {
        "File" => "menu.File",
        "Edit" => "menu.Edit",
        "View" => "menu.View",
        "插件" => "menu.Plugins",
        "测试" => "menu.Test",
        "Window" => "menu.Window",
        _ => "menu.Help",
    }
}

pub fn tab_rect_key(t: RibbonTab) -> &'static str {
    match t {
        RibbonTab::Home => "tab.Home",
        RibbonTab::Model => "tab.Model",
        RibbonTab::Avatar => "tab.Avatar",
        RibbonTab::Ui => "tab.UI",
        RibbonTab::Script => "tab.Script",
        RibbonTab::Plugins => "tab.Plugins",
    }
}

pub fn run_type_key(t: RunType) -> &'static str {
    match t {
        RunType::Test => "runtype.Test",
        RunType::TestHere => "runtype.TestHere",
        RunType::Run => "runtype.Run",
        RunType::ServerClients => "runtype.ServerClients",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_shortcut_labels() {
        assert_eq!(mac_shortcut_label("Ctrl+Shift+S"), "⇧⌘S");
        assert_eq!(mac_shortcut_label("Ctrl+Alt+F6"), "Option+⌘F6");
        assert_eq!(mac_shortcut_label("Alt+P"), "Option+P");
        assert_eq!(mac_shortcut_label("F5"), "F5");
        assert_eq!(mac_shortcut_label("Del"), "Delete");
    }

    /// Every menu shortcut parses.
    #[test]
    fn shortcuts_parse() {
        fn walk(items: &[M], bad: &mut Vec<String>) {
            for m in items {
                match m {
                    I(l, sc, _) if !sc.is_empty() && parse_shortcut(sc).is_none() => bad.push(format!("{l}: {sc}")),
                    Sub(_, s) => walk(s, bad),
                    _ => {}
                }
            }
        }
        let mut bad = Vec::new();
        for (_, items) in MENUS {
            walk(items, &mut bad);
        }
        assert!(bad.is_empty(), "unparsed shortcuts: {bad:?}");
    }
}
