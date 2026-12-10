//! File > Save as Project Folder… and File > Project Settings…: the windows
//! for src/project_export.rs and src/project_config.rs.

use std::path::PathBuf;

use crate::app::Editor;
use crate::project::FileKind;
use crate::project_config::{kind_label, LineEndings, LuaExt, ProjectConfig, SyncRule, KINDS};
use crate::project_export::{ExportOptions, CONTAINERS};

/// Save as Project Folder: where, and what goes to files.
pub struct ExportDialog {
    pub opts: ExportOptions,
    /// The folder the project folder is made in.
    pub parent: String,
    pub open_after: bool,
    /// Keep this place open and attach the new folder with File Sync
    /// (Place wins), instead of reopening it as a project.
    pub attach_after: bool,
    pub error: Option<String>,
}

/// Project Settings: an editable copy of the open project's settings.
pub struct SettingsDialog {
    pub cfg: ProjectConfig,
    pub ignore_text: String,
    pub error: Option<String>,
}

fn safe_name(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_alphanumeric() || "-_ ".contains(c) { c } else { '_' }).collect();
    let s = s.trim().replace(' ', "-");
    if s.is_empty() { "game".into() } else { s }
}

impl Editor {
    pub fn open_export_dialog(&mut self) {
        let name = self.game
            .doc
            .cloud
            .as_ref()
            .map(|c| if c.experience.is_empty() { c.name.clone() } else { c.experience.clone() })
            .or_else(|| self.game.doc.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "game".into());
        let parent = self.game
            .doc
            .path
            .as_ref()
            .and_then(|p| p.parent())
            .map(PathBuf::from)
            .unwrap_or_else(rustudio_core::paths::home);
        self.project_export = Some(ExportDialog {
            opts: ExportOptions { name: safe_name(&name), ..Default::default() },
            parent: parent.display().to_string(),
            open_after: true,
            attach_after: false,
            error: None,
        });
    }

    /// File Sync's "New project…": the same window, set to attach the new
    /// folder to the open place.
    pub fn open_export_dialog_attach(&mut self) {
        self.open_export_dialog();
        if let Some(d) = &mut self.project_export {
            d.open_after = false;
            d.attach_after = true;
        }
    }

    pub fn open_settings_dialog(&mut self) {
        let Some(st) = self.project.as_ref() else { return };
        let cfg = (*st.config).clone();
        self.project_settings = Some(SettingsDialog { ignore_text: cfg.ignore_globs.join("\n"), cfg, error: None });
    }

    /// Draws the open project windows (once a frame).
    pub fn project_windows(&mut self, ctx: &egui::Context) {
        self.export_window(ctx);
        self.settings_window(ctx);
    }

    fn export_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.project_export.take() else { return };
        let mut open = true;
        let mut go = false;
        let mut browse: Option<String> = None;
        let root = self.game.doc.dom.root_ref();
        let present: Vec<(&str, bool)> = CONTAINERS
            .iter()
            .copied()
            .filter(|(c, _)| {
                let mut r = root;
                c.split('/').all(|seg| {
                    let next = self.game.doc.dom.get_by_ref(r).and_then(|i| {
                        i.children().iter().copied().find(|k| self.game.doc.dom.get_by_ref(*k).is_some_and(|x| x.name == seg))
                    });
                    next.map(|n| r = n).is_some()
                })
            })
            .collect();
        egui::Window::new("另存为项目文件夹")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label("将此场景保存为 Rojo / Argon 项目文件夹：脚本保存为独立文件，其余内容保存在项目文件夹中的场景文件内。");
                ui.add_space(6.0);
                egui::Grid::new("export_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("项目名称");
                    ui.text_edit_singleline(&mut d.opts.name);
                    ui.end_row();
                    ui.label("创建位置");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut d.parent).desired_width(260.0));
                        if ui.button("浏览…").clicked() {
                            browse = Some(d.parent.clone());
                        }
                    });
                    ui.end_row();
                    ui.label("文件夹");
                    ui.label(PathBuf::from(&d.parent).join(safe_name(&d.opts.name)).display().to_string());
                    ui.end_row();
                });
                ui.add_space(6.0);
                ui.label("同步到文件：");
                ui.columns(2, |cols| {
                    for (n, (c, _)) in present.iter().enumerate() {
                        let mut on = d.opts.containers.iter().any(|x| x == c);
                        if cols[n % 2].checkbox(&mut on, *c).changed() {
                            d.opts.containers.retain(|x| x != c);
                            if on {
                                d.opts.containers.push(c.to_string());
                            }
                        }
                    }
                });
                ui.add_space(6.0);
                ui.checkbox(&mut d.opts.lua, "使用 .lua 而不是 .luau");
                ui.checkbox(&mut d.opts.sourcemap, "持续更新 sourcemap.json（供 luau-lsp 使用）");
                if ui
                    .checkbox(&mut d.attach_after, "通过文件同步关联到当前场景")
                    .on_hover_text("保持当前场景打开，并将新文件夹与其关联（以场景为准，不会修改场景内容）")
                    .changed()
                    && d.attach_after
                {
                    d.open_after = false;
                }
                if ui.checkbox(&mut d.open_after, "之后打开项目文件夹").changed() && d.open_after {
                    d.attach_after = false;
                }
                if let Some(e) = &d.error {
                    ui.colored_label(egui::Color32::from_rgb(230, 90, 80), e);
                }
                ui.add_space(4.0);
                if ui.button("另存为项目文件夹").clicked() {
                    go = true;
                }
            });
        if let Some(start) = browse {
            use crate::file_dialog::{Kind, Purpose};
            let fd = crate::file_dialog::Request::new().set_directory(&start);
            self.dialogs.start(Purpose::ProjectParent, fd, Kind::PickFolder);
        }
        if go {
            let dir = PathBuf::from(&d.parent).join(safe_name(&d.opts.name));
            let mut opts = d.opts.clone();
            opts.name = safe_name(&opts.name);
            if let Some(c) = &self.game.doc.cloud {
                opts.place_id = Some(c.place_id);
                opts.game_id = Some(c.universe_id);
            }
            match crate::project_export::export(&self.game.doc, &dir, &opts) {
                Ok(rep) => {
                    self.info(format!(
                        "Saved as project folder {}: {} scripts, {} folders, {} model files",
                        dir.display(),
                        rep.scripts,
                        rep.folders,
                        rep.models
                    ));
                    for w in rep.warnings.iter().take(20) {
                        self.warn(format!("Project export: {w}"));
                    }
                    if d.attach_after {
                        if let Err(e) = self.file_sync_attach(&rep.project_file, crate::file_sync::settings::Initial::Place) {
                            self.error(format!("Saved the project, but File Sync couldn't attach it: {e}"));
                        }
                    } else if d.open_after {
                        self.open_project(&rep.project_file);
                    }
                    return;
                }
                Err(e) => d.error = Some(e),
            }
        }
        if open {
            self.project_export = Some(d);
        }
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.project_settings.take() else { return };
        if self.project.is_none() {
            return;
        }
        let mut open = true;
        let mut save = false;
        let mut write_map = false;
        egui::Window::new("项目设置")
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .open(&mut open)
            .show(ctx, |ui| {
                let c = &mut d.cfg;
                ui.label(format!("{}", c.root.display()));
                ui.add_space(4.0);
                egui::CollapsingHeader::new("文件").default_open(true).show(ui, |ui| {
                    egui::Grid::new("ps_files").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        ui.label("新建脚本文件");
                        egui::ComboBox::from_id_salt("ps_lua")
                            .selected_text(match c.lua_ext { LuaExt::Auto => "与文件夹保持一致", LuaExt::Luau => ".luau", LuaExt::Lua => ".lua" })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut c.lua_ext, LuaExt::Auto, "与文件夹保持一致");
                                ui.selectable_value(&mut c.lua_ext, LuaExt::Luau, ".luau");
                                ui.selectable_value(&mut c.lua_ext, LuaExt::Lua, ".lua");
                            });
                        ui.end_row();
                        ui.label("换行符");
                        egui::ComboBox::from_id_salt("ps_le")
                            .selected_text(match c.line_endings { LineEndings::Keep => "保留每个文件原有设置", LineEndings::Lf => "LF", LineEndings::Crlf => "CRLF" })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut c.line_endings, LineEndings::Keep, "保留每个文件原有设置");
                                ui.selectable_value(&mut c.line_endings, LineEndings::Lf, "LF");
                                ui.selectable_value(&mut c.line_endings, LineEndings::Crlf, "CRLF");
                            });
                        ui.end_row();
                        ui.label("已删除的实例");
                        egui::ComboBox::from_id_salt("ps_trash")
                            .selected_text(if c.trash { "移至回收站" } else { "直接删除" })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut c.trash, true, "移至回收站");
                                ui.selectable_value(&mut c.trash, false, "直接删除");
                            });
                        ui.end_row();
                    });
                    ui.checkbox(&mut c.emit_legacy_scripts, "旧版脚本（.client 文件作为 LocalScript；关闭时使用带 RunContext 的 Script）");
                });
                egui::CollapsingHeader::new("源映射").default_open(true).show(ui, |ui| {
                    ui.checkbox(&mut c.sourcemap, "持续更新源映射文件（luau-lsp 会读取）");
                    ui.horizontal(|ui| {
                        ui.label("文件");
                        ui.text_edit_singleline(&mut c.sourcemap_path);
                    });
                    ui.checkbox(&mut c.sourcemap_non_scripts, "包含非脚本实例");
                    if ui.button("立即写入").clicked() {
                        write_map = true;
                    }
                });
                egui::CollapsingHeader::new("忽略的文件").default_open(true).show(ui, |ui| {
                    ui.label("Glob 匹配规则，每行一条（相对于项目文件夹）：");
                    ui.add(egui::TextEdit::multiline(&mut d.ignore_text).desired_rows(3).desired_width(f32::INFINITY).hint_text("**/*.spec.luau"));
                });
                egui::CollapsingHeader::new("同步规则").default_open(true).show(ui, |ui| {
                    ui.label("按从上到下的顺序，在默认规则之前尝试。匹配项目中的文件名或文件路径。");
                    let mut remove = None;
                    let mut swap = None;
                    egui::Grid::new("ps_rules").num_columns(6).spacing([6.0, 4.0]).striped(true).show(ui, |ui| {
                        ui.strong("匹配规则");
                        ui.strong("转换为");
                        ui.strong("名称后缀");
                        ui.strong("文件夹初始化文件");
                        ui.strong("排除");
                        ui.label("");
                        ui.end_row();
                        let n = c.rules.len();
                        for (i, r) in c.rules.iter_mut().enumerate() {
                            ui.add(egui::TextEdit::singleline(&mut r.pattern).desired_width(120.0).hint_text("*.server.lua"));
                            egui::ComboBox::from_id_salt(("ps_kind", i)).selected_text(kind_label(r.kind)).show_ui(ui, |ui| {
                                for (_, label, k) in KINDS {
                                    ui.selectable_value(&mut r.kind, *k, *label);
                                }
                            });
                            let mut suffix = r.suffix.clone().unwrap_or_default();
                            if ui.add(egui::TextEdit::singleline(&mut suffix).desired_width(90.0).hint_text("auto")).changed() {
                                r.suffix = (!suffix.is_empty()).then_some(suffix);
                            }
                            let mut child = r.child_pattern.clone().unwrap_or_default();
                            if ui.add(egui::TextEdit::singleline(&mut child).desired_width(110.0).hint_text("init.server.lua")).changed() {
                                r.child_pattern = (!child.is_empty()).then_some(child);
                            }
                            let mut ex = r.exclude.join(", ");
                            if ui.add(egui::TextEdit::singleline(&mut ex).desired_width(100.0)).changed() {
                                r.exclude = ex.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                            }
                            ui.horizontal(|ui| {
                                if ui.add_enabled(i > 0, egui::Button::new("↑").small()).clicked() {
                                    swap = Some((i, i - 1));
                                }
                                if ui.add_enabled(i + 1 < n, egui::Button::new("↓").small()).clicked() {
                                    swap = Some((i, i + 1));
                                }
                                if ui.small_button(rustudio_engine::ti::text("x", 12.0)).clicked() {
                                    remove = Some(i);
                                }
                            });
                            ui.end_row();
                        }
                    });
                    if let Some((a, b)) = swap {
                        c.rules.swap(a, b);
                    }
                    if let Some(i) = remove {
                        c.rules.remove(i);
                    }
                    if ui.button("添加规则").clicked() {
                        c.rules.push(SyncRule {
                            pattern: String::new(),
                            kind: Some(FileKind::Module),
                            child_pattern: None,
                            exclude: Vec::new(),
                            suffix: None,
                        });
                    }
                });
                ui.add_space(6.0);
                ui.label("设置已保存到 rustudio.toml；共享配置项（syncRules、ignore globs、emitLegacyScripts）也已写入项目文件，供 Rojo / Argon 使用。");
                if let Some(e) = &d.error {
                    ui.colored_label(egui::Color32::from_rgb(230, 90, 80), e);
                }
                if ui.button("保存并重新加载项目").clicked() {
                    save = true;
                }
            });
        if write_map {
            let doc = &self.game.doc;
            if let Some(st) = self.project.as_mut() {
                let mut tmp = (*st.config).clone();
                tmp.sourcemap = true;
                tmp.sourcemap_path = d.cfg.sourcemap_path.clone();
                tmp.sourcemap_non_scripts = d.cfg.sourcemap_non_scripts;
                let keep = std::mem::replace(&mut st.config, std::sync::Arc::new(tmp));
                st.update_sourcemap(doc);
                st.config = keep;
                let p = st.root.join(&d.cfg.sourcemap_path);
                self.info(format!("Project: wrote {}", p.display()));
            }
        }
        if save {
            d.cfg.ignore_globs = d.ignore_text.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
            d.cfg.rules.retain(|r| !r.pattern.trim().is_empty());
            let bad: Vec<String> = d
                .cfg
                .ignore_globs
                .iter()
                .chain(d.cfg.rules.iter().map(|r| &r.pattern))
                .filter(|g| glob::Pattern::new(g).is_err())
                .cloned()
                .collect();
            if !bad.is_empty() {
                d.error = Some(format!("Not a valid glob pattern: {}", bad.join(", ")));
            } else if let Some(file) = self.project.as_ref().map(|p| p.file.clone()) {
                // Edits outside the synced files go to the place first.
                if self.project.as_ref().is_some_and(|p| p.place_dirty) {
                    self.save_project();
                }
                match d.cfg.save(&file) {
                    Ok(()) => {
                        self.open_project(&file);
                        self.info("Project settings saved");
                        return;
                    }
                    Err(e) => d.error = Some(e),
                }
            }
        }
        if open {
            self.project_settings = Some(d);
        }
    }
}
