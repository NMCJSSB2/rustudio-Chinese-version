//! Studio's viewport menu. Commands share the ribbon's availability and dispatch.
use crate::app::Editor;
use egui::{PointerButton, Response, Ui};

impl Editor {
    pub(crate) fn viewport_context_menu(&mut self, ui: &mut Ui, response: &Response) {
        if self.game.is_playing() { return; }
        if response.clicked_by(PointerButton::Secondary) {
            if let Some(p) = response.interact_pointer_pos() {
                let hit = self
                    .ui
                    .show_gui
                    .then(|| self.game.gui.object_at(p))
                    .flatten()
                    .or_else(|| self.pick(response.rect, p, ui.input(|i| i.modifiers.alt)));
                match hit {
                    Some(r) if !self.game.doc.selection.contains(&r) => self.select(vec![r]),
                    None => self.select(Vec::new()),
                    _ => {}
                }
            }
        }
        let mut action = None;
        response.context_menu(|ui| {
            ui.set_min_width(254.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut item = |ui: &mut Ui, label: &str, shortcut: &str, command: &'static str| {
                let enabled = match command {
                    "parents" => self.game.doc.selection.iter().any(|r| self.game.doc.dom.get_by_ref(*r).is_some_and(|i| i.parent().is_some())),
                    "children" => self.game.doc.selection.iter().any(|r| self.game.doc.dom.get_by_ref(*r).is_some_and(|i| !i.children().is_empty())),
                    "focus" => self.selection_bounds().is_some(),
                    _ => self.action_state(command).0,
                };
                // Checkable items (Align Dragged Objects) show their tick.
                let checked = if command == "align_dragged" { self.action_state(command).1 } else { None };
                if crate::studio_actions::menu_item_at(ui, label, shortcut, enabled, checked, 182.0, 254.0).clicked() {
                    action = Some(command);
                    ui.close();
                }
            };
            item(ui,"剪切","Ctrl+X","cut");
            item(ui,"复制","Ctrl+C","copy");
            ui.add_enabled_ui(false, |ui| { ui.menu_button("复制为", |_| {}); });
            item(ui,"粘贴","Ctrl+V","paste");
            item(ui,"粘贴到…","Ctrl+Shift+V","paste_into");
            item(ui,"粘贴到原始位置","","paste_original");
            item(ui,"粘贴到原始位置（到…）","","paste_into_original");
            item(ui,"复制副本","Ctrl+D","duplicate");
            item(ui,"删除","Del","delete");
            ui.separator();
            let group_label = if self.game.doc.should_group_as_frame(&self.game.doc.selection) {
                "编组为 Frame"
            } else {
                "编组为 Model"
            };
            item(ui,group_label,"Ctrl+G","group");
            item(ui,"编组为 Folder","Ctrl+Alt+G","group_folder");
            item(ui,"取消编组","Ctrl+U","ungroup");
            item(ui,"并集","Ctrl+Shift+G","union");
            item(ui,"交集","Ctrl+Shift+I","intersect");
            item(ui,"差集","Ctrl+Shift+N","negate");
            item(ui,"分离","Ctrl+Shift+U","separate");
            ui.add_enabled_ui(false, |ui| { ui.menu_button("生成", |_| {}); });
            item(ui,"选择父级","","parents");
            item(ui,"选择子级","","children");
            item(ui,"缩放到","F","focus");
            item(ui,"显示方向指示器","","orientation_indicator");
            item(ui,"对齐拖动的对象","","align_dragged");
            ui.separator();
            item(ui,"选择连接","Alt+C","connections");
            item(ui,"选择连接 0","Alt+1","connection_0");
            item(ui,"选择连接 1","Alt+2","connection_1");
            item(ui,"交换附件","","swap_attachments");
            ui.separator();
            item(ui,"插入零件","","part");
            item(ui,"插入对象…","Ctrl+I","insert_object");
            ui.separator();
            for label in ["转换为 Package", "发布到 Package", "撤销对 Package 的更改", "获取最新 Package", "查看脚本更改…", "Package 详情", "全部更新", "比较 Package 版本"] {
                item(ui,label,"","unsupported_package");
            }
            ui.separator();
            item(ui,"帮助","","documentation");
        });
        if let Some(action) = action {
            match action {
                "parents" | "children" => {
                    let mut refs = Vec::new();
                    for r in &self.game.doc.selection {
                        if let Some(i) = self.game.doc.dom.get_by_ref(*r) {
                            if action == "parents" {
                                if i.parent().is_some() && !refs.contains(&i.parent()) { refs.push(i.parent()); }
                            } else {
                                for r in i.children() { if !refs.contains(r) { refs.push(*r); } }
                            }
                        }
                    }
                    self.select(refs);
                }
                "focus" => self.focus_selection(),
                _ => self.ui_action(ui.ctx(), action),
            }
        }
    }
}
