//! View > GPU Driver: which graphics adapter and driver this run draws
//! with, whether weak-GPU mode is on (gpu_caps.rs), and, on Android, the
//! switch for the Mesa Vulkan driver the APK ships for the device — Turnip
//! on Snapdragon, PanVK on Mali (src/android/turnip.rs) — with Turnip's
//! debug switches. The 3D view's quality itself (Automatic or manual
//! quality, 3D resolution, shading detail, shadows, ambient occlusion,
//! bloom, the frame limit) is File > Studio Settings > rustudio >
//! Performance (crates/rustudio-core/src/rustudio_settings.rs). Built for
//! a thumb: check boxes and buttons, nothing to drag.

use egui::RichText;

use crate::app::Editor;

impl Editor {
    /// The window, while View > GPU Driver has it open.
    pub fn graphics_settings_ui(&mut self, ctx: &egui::Context) {
        if !self.ui.graphics_settings {
            return;
        }
        let mut open = true;
        let screen = ctx.content_rect();
        egui::Window::new("GPU 驱动")
            .id(egui::Id::new("graphics_settings_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(380.0)
            .default_pos(screen.center() - egui::vec2(200.0, (screen.height() * 0.45).min(320.0)))
            // (a phone's screen is shorter than the rows: the rest scrolls)
            .vscroll(true)
            .show(ctx, |ui| self.graphics_settings_body(ui));
        self.ui.graphics_settings = open;
    }

    fn graphics_settings_body(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().interact_size.y = ui.spacing().interact_size.y.max(28.0);
        match self.game.render_state.as_ref() {
            Some(rs) => {
                let i = rs.adapter.get_info();
                ui.label(RichText::new(&i.name).strong());
                ui.small(format!("{:?}, {:?}; driver {} {}", i.backend, i.device_type, i.driver, i.driver_info).trim_end().to_string());
                ui.small(format!("Surface {:?}", rs.target_format));
            }
            None => {
                ui.label(RichText::new("没有可用的 GPU 渲染器").strong());
            }
        }
        if rustudio_core::rustudio_settings::weak_gpu() {
            ui.small("弱显卡模式：自动画质从最低档开始，并根据帧耗时逐步提高（设置 RUSTUDIO_LOWEND=0 可关闭）。");
        }
        ui.small(RichText::new("图形质量、3D 分辨率、着色细节、阴影和帧率限制：文件 > Studio 设置 > rustudio > 性能。").weak());
        #[cfg(target_os = "android")]
        gpu_driver_section(ui);
        #[cfg(target_os = "android")]
        shader_section(ui);
        frame_report_section(ui);
    }
}

/// The last frame report (perf_report.rs: the same line that goes to the
/// log every few seconds), to read on the phone and to copy.
fn frame_report_section(ui: &mut egui::Ui) {
    let Some(line) = rustudio_player::perf_report::last_line() else { return };
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(RichText::new("帧报告").strong());
        if ui.small_button("复制").on_hover_text("复制下方的行（该内容也会每隔几秒写入日志）。").clicked() {
            ui.ctx().copy_text(line.clone());
        }
    });
    ui.small(RichText::new("最近几秒的数据：帧间隔、每帧 CPU 与 GPU 耗时及其分布、3D 视图的质量等级和尺寸，以及触发帧渲染的原因。").weak());
    ui.add(egui::Label::new(RichText::new(&line).small()).wrap());
}

/// Android: which Vulkan driver this run has, and the switch for the
/// Mesa driver the APK ships for the device — Turnip on Snapdragon, PanVK
/// on Mali (src/android/turnip.rs; takes effect at the next start).
#[cfg(target_os = "android")]
fn gpu_driver_section(ui: &mut egui::Ui) {
    use crate::android::turnip;
    ui.separator();
    ui.label(RichText::new("Vulkan 驱动").strong());
    let st = turnip::status();
    if st.device.is_empty() {
        ui.small(format!("本次运行使用设备自带驱动（{}）。", st.note));
    } else {
        ui.small(format!("本次运行：{} — {}。", st.device, st.driver));
    }
    let renderer = turnip::renderer();
    if !renderer.is_empty() {
        ui.small(format!("当前渲染器：{renderer}。"));
    }
    if !(st.available || st.active) {
        return;
    }
    let mesa = st.mesa.unwrap_or(turnip::Mesa::Turnip);
    let mut on = turnip::wanted();
    if ui
        .checkbox(&mut on, format!("{}（Mesa）Vulkan 驱动", mesa.name()))
        .on_hover_text(format!("从下次启动起，使用 Mesa 开源 {} 驱动替代手机自带驱动。默认关闭：它在许多手机上渲染更快，但也可能在部分设备上崩溃；如果应用无法启动或启动后很快关闭，请取消勾选。", mesa.gpus()))
        .changed()
    {
        turnip::set_wanted(on);
    }
    if !on && !st.active {
        ui.small(RichText::new(format!("默认关闭。{} 在许多 {} 手机上速度更快，但部分设备可能崩溃；如果 3D 视图运行缓慢，可以尝试开启。", mesa.name(), mesa.gpus())).weak());
    }
    if turnip::failed_last_time() {
        ui.horizontal_wrapped(|ui| {
            ui.small(RichText::new("上次启用后未能成功显示第一帧，因此已自动关闭。").weak());
            if ui.small_button("重试").clicked() {
                turnip::retry();
            }
        });
    } else if on != st.active {
        ui.small(RichText::new("下次启动时生效。").weak());
    }
    // (TU_DEBUG is Turnip's; PanVK has switches of its own, PAN_MESA_DEBUG,
    // none of which the window offers yet)
    if st.active && mesa == turnip::Mesa::Turnip {
        turnip_switches(ui);
    }
}

/// Android: the shaders are compiled on this device (nothing comes
/// precompiled), what the startup warm-up and the driver's caches did
/// this run, and the switch that has the next start compile everything
/// afresh (src/android/shader_cache.rs).
#[cfg(target_os = "android")]
fn shader_section(ui: &mut egui::Ui) {
    use crate::android::shader_cache;
    ui.separator();
    ui.label(RichText::new("着色器").strong());
    ui.small(RichText::new("每个着色器都会由本机驱动编译：启动时在工作线程中预热，并在渲染流程首次使用时编译。不会从桌面端预先编译；下方显示的是本机驱动缓存，并会在多次运行之间保留。").weak());
    ui.small(rustudio_render::render::shader_warmup_summary().unwrap_or_else(|| "着色器预热：本次运行未启用（可能是 RUSTUDIO_SHADER_WARMUP=0，或当前使用 OpenGL 适配器）。".to_string()));
    ui.small(rustudio_render::pipeline_cache::summary());
    if let Some(note) = shader_cache::note() {
        ui.small(note);
    }
    let mut rebuild = shader_cache::rebuild_wanted();
    if ui
        .checkbox(&mut rebuild, "下次启动时重建着色器缓存")
        .on_hover_text("删除管线缓存和 Mesa 着色器缓存，让下次启动时在本机重新编译所有着色器（首次渲染会较慢，之后缓存会重新建立）。适用于驱动更新后，或原本流畅的画面开始卡顿时。")
        .changed()
    {
        shader_cache::set_rebuild(rebuild);
    }
    if rebuild {
        ui.small(RichText::new("下次启动时生效。").weak());
    }
}

/// Turnip's own switches (`TU_DEBUG` options), for when something draws
/// wrong with it: the live ones change the running driver as the box is
/// ticked (Mesa watches the file they are kept in), the others at the
/// next start. The choice stays until "Default".
#[cfg(target_os = "android")]
fn turnip_switches(ui: &mut egui::Ui) {
    use crate::android::turnip;
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Turnip 开关").strong());
        if !turnip::debug_flags_default() && ui.small_button("默认").clicked() {
            turnip::reset_debug_flags();
        }
    });
    ui.small(RichText::new("LRZ 默认关闭（在 Adreno 650 上使用 Mesa 26.3.0 开启它会导致地形区块丢失）；Adreno 6xx 上也默认关闭带宽压缩（曾导致 Snapdragon 865 手机在 Turnip 首帧时重启）。如果出现其他几何体缺失或闪烁，请按列表顺序逐项尝试；标注为下次启动生效的选项需要重启应用。").weak());
    let flags = turnip::debug_flags();
    for s in turnip::SWITCHES {
        let mut on = flags.iter().any(|f| f == s.flag);
        let label = if s.live { s.name.to_string() } else { format!("{}（下次启动生效）", s.name) };
        if ui.checkbox(&mut on, label).on_hover_text(format!("{}\nTU_DEBUG={}", s.hint, s.flag)).changed() {
            turnip::set_debug_flag(s.flag, on);
        }
    }
}
