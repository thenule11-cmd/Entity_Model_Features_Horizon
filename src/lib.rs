use mod_api::{
    self, ClientHost, ClientTickPostEvent, DrawContext, Flow, GuiVertex, Hooks, KeyRegistration,
    Registrar, RegistrationContext, RenderGuiPostEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent, ScreenRenderPostEvent,
    ScreenRenderPreEvent, SubmitCustomGeometryEvent, WorldDepth, WorldLine,
};
use std::f32::consts::FRAC_PI_2;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

mod cem;
mod config;
mod expr;

const ID: &str = "entity_model_features";

const ACCENT: u32 = 0xFF34_D399; // EMF emerald
const ACCENT_DIM: u32 = 0xFF0E_4A3A;
const CYAN: u32 = 0xFF38_BDF8;
const PANEL_BG: u32 = 0xE60D_1318;
const CARD_BG: u32 = 0x16FF_FFFF;
const BORDER: u32 = 0x2BFF_FFFF;
const WHITE: u32 = 0xFFF2_F5F8;
const MUTED: u32 = 0xFF8B_98A5;
const DARK: u32 = 0xFF0A_1210;

struct State {
    cfg: config::EmfConfig,
    registry: cem::CemRegistry,
    loaded: bool,
    dirty: bool,
    pending_close: bool,
    binding_menu: bool,
    new_menu_key: Option<String>,
    dragging: Option<usize>, // 0 = LOD distance, 1 = animation rate
    opened: Option<Instant>,
    status_note: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            cfg: config::EmfConfig::default(),
            registry: cem::CemRegistry::default(),
            loaded: false,
            dirty: false,
            pending_close: false,
            binding_menu: false,
            new_menu_key: None,
            dragging: None,
            opened: None,
            status_note: "Ready — place .jem packs in resourcepacks/".to_string(),
        }
    }
}

#[derive(Clone, Copy)]
enum Hit {
    Close,
    Toggle(&'static str),
    Reload,
    RebindMenu,
    Slider(usize),
}

const TOGGLES: [(&str, &str); 8] = [
    ("enabled", "EMF Enabled"),
    ("allow_cem_models", "Custom Entity Models (.jem)"),
    ("allow_animations", "Model Animations"),
    ("allow_modded_models", "Modded Entity Parity"),
    ("vanilla_model_physics", "Vanilla Physics"),
    ("debug_boxes", "CEM Debug Wireframes"),
    ("debug_pivots", "Show Pivot Crosshairs"),
    ("show_hud_badge", "Show Status Badge"),
];

fn toggle_value(cfg: &config::EmfConfig, key: &str) -> bool {
    match key {
        "enabled" => cfg.enabled,
        "allow_cem_models" => cfg.allow_cem_models,
        "allow_animations" => cfg.allow_animations,
        "allow_modded_models" => cfg.allow_modded_models,
        "vanilla_model_physics" => cfg.vanilla_model_physics,
        "debug_boxes" => cfg.debug_boxes,
        "debug_pivots" => cfg.debug_pivots,
        _ => cfg.show_hud_badge,
    }
}

fn flip_toggle(cfg: &mut config::EmfConfig, key: &str) {
    match key {
        "enabled" => cfg.enabled = !cfg.enabled,
        "allow_cem_models" => cfg.allow_cem_models = !cfg.allow_cem_models,
        "allow_animations" => cfg.allow_animations = !cfg.allow_animations,
        "allow_modded_models" => cfg.allow_modded_models = !cfg.allow_modded_models,
        "vanilla_model_physics" => cfg.vanilla_model_physics = !cfg.vanilla_model_physics,
        "debug_boxes" => cfg.debug_boxes = !cfg.debug_boxes,
        "debug_pivots" => cfg.debug_pivots = !cfg.debug_pivots,
        _ => cfg.show_hud_badge = !cfg.show_hud_badge,
    }
}

fn panel_rect(w: f32, h: f32) -> [f32; 4] {
    let pw = 560.0_f32.min(w - 32.0);
    let ph = 380.0_f32.min(h - 32.0);
    [((w - pw) * 0.5).floor(), ((h - ph) * 0.5).floor(), pw, ph]
}

fn layout(w: f32, h: f32) -> Vec<([f32; 4], Hit)> {
    let [px, py, pw, ph] = panel_rect(w, h);
    let mut out = Vec::new();
    out.push(([px + pw - 36.0, py + 12.0, 24.0, 24.0], Hit::Close));

    let gx = px + 18.0;
    let gw = pw - 36.0;
    let bw = (gw - 10.0) * 0.5;
    for (idx, &(k, _)) in TOGGLES.iter().enumerate() {
        let r = idx / 2;
        let c = idx % 2;
        out.push(([gx + c as f32 * (bw + 10.0), py + 66.0 + r as f32 * 36.0, bw, 30.0], Hit::Toggle(k)));
    }
    out.push(([gx, py + 220.0, bw, 34.0], Hit::Slider(0)));
    out.push(([gx + bw + 10.0, py + 220.0, bw, 34.0], Hit::Slider(1)));
    out.push(([gx, py + 272.0, bw, 32.0], Hit::Reload));
    out.push(([gx + bw + 10.0, py + 272.0, bw, 32.0], Hit::RebindMenu));
    let _ = ph;
    out
}

fn inside([x, y, w, h]: [f32; 4], [mx, my]: [f32; 2]) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}

fn rounded_outline([x, y, w, h]: [f32; 4], r: f32) -> Vec<[f32; 2]> {
    const STEPS: usize = 6;
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let corners = [
        (x + w - r, y + h - r),
        (x + r, y + h - r),
        (x + r, y + r),
        (x + w - r, y + r),
    ];
    let mut pts = Vec::with_capacity(4 * (STEPS + 1));
    for (q, (cx, cy)) in corners.into_iter().enumerate() {
        for s in 0..=STEPS {
            let a = (q as f32 + s as f32 / STEPS as f32) * FRAC_PI_2;
            pts.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    pts
}

fn draw_rect(draw: &mut dyn DrawContext, rect: [f32; 4], r: f32, color: u32) {
    let [x, y, w, h] = rect;
    let pts = rounded_outline(rect, r);
    let center = GuiVertex { pos: [x + w * 0.5, y + h * 0.5], argb: color };
    let mut mesh = Vec::with_capacity(pts.len());
    for i in 0..pts.len() {
        let j = (i + 1) % pts.len();
        mesh.push([
            center,
            GuiVertex { pos: pts[i], argb: color },
            GuiVertex { pos: pts[j], argb: color },
        ]);
    }
    draw.triangles(&mesh);
}

fn draw_outline(draw: &mut dyn DrawContext, rect: [f32; 4], r: f32, color: u32) {
    let outer = rounded_outline(rect, r);
    let inner = rounded_outline([rect[0] + 1.0, rect[1] + 1.0, rect[2] - 2.0, rect[3] - 2.0], (r - 1.0).max(0.0));
    let mut mesh = Vec::new();
    for i in 0..outer.len() {
        let j = (i + 1) % outer.len();
        let a = GuiVertex { pos: outer[i], argb: color };
        let b = GuiVertex { pos: outer[j], argb: color };
        let c = GuiVertex { pos: inner[j], argb: color };
        let d = GuiVertex { pos: inner[i], argb: color };
        mesh.extend([[a, b, c], [a, c, d]]);
    }
    draw.triangles(&mesh);
}

fn pretty_key(key: &str) -> String {
    key.trim_start_matches("key.keyboard.")
        .trim_start_matches("key.")
        .replace('.', " ")
        .to_uppercase()
}

pub struct Mod {
    state: Mutex<State>,
}

impl Default for Mod {
    fn default() -> Self {
        Self { state: Mutex::new(State::default()) }
    }
}

impl Mod {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        registrar.register_key_mapping(
            KeyRegistration::new("emf_menu", "key.keyboard.f7").label("EMF Settings"),
        );
        registrar.register_key_mapping(
            KeyRegistration::new("emf_reload", "key.keyboard.unknown").label("Reload EMF Models"),
        );
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let instance_dir = host.instance_dir().to_path_buf();
        let cfg_path = instance_dir.join("config").join("entity_model_features.txt");
        let mut s = self.state();
        if !s.loaded {
            s.cfg.load(&cfg_path);
            s.registry.scan_instance(&instance_dir);
            s.status_note = format!(
                "Loaded {} .jem model(s), {} anim rule(s) from {} pack(s)",
                s.registry.models.len(),
                s.registry.animation_rules,
                s.registry.scanned_packs,
            );
            s.new_menu_key = Some(s.cfg.menu_key.clone());
            s.loaded = true;
        }
        if s.dirty && s.dragging.is_none() {
            s.cfg.save(&cfg_path);
            s.dirty = false;
        }
        let rebind = s.new_menu_key.take();
        let close_now = s.pending_close;
        s.pending_close = false;
        drop(s);

        if close_now {
            host.mod_screen_close(ID);
        }
        if let Some(key) = rebind {
            host.set_keybind(ID, "emf_menu", &key, 0);
        }
        if host.consume_click(ID, "emf_reload") {
            let mut st = self.state();
            st.registry.scan_instance(&instance_dir);
            st.status_note = format!(
                "Reloaded {} .jem model(s), {} anim rule(s)",
                st.registry.models.len(),
                st.registry.animation_rules,
            );
        }
        if host.consume_click(ID, "emf_menu") {
            self.state().opened = Some(Instant::now());
            host.mod_screen_open(ID);
        }
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        let s = self.state();
        if !s.cfg.enabled || !s.cfg.show_hud_badge || host.mod_screen() == Some(ID) {
            return;
        }
        let label = format!("EMF · {} CEM", s.registry.models.len());
        drop(s);
        let tw = event.draw.text_width(&label) as f32;
        event.draw.blur_region([12.0, 12.0, tw + 20.0, 22.0], 6.0, Some(10.0));
        draw_rect(&mut *event.draw, [12.0, 12.0, tw + 20.0, 22.0], 6.0, 0xB80E_161B);
        draw_outline(&mut *event.draw, [12.0, 12.0, tw + 20.0, 22.0], 6.0, ACCENT);
        event.draw.text(&label, [22.0, 19.0], WHITE, false);
    }

    fn screen_render_pre(&self, host: &dyn ClientHost, _: &mut ScreenRenderPreEvent<'_>) -> Flow {
        if host.mod_screen() == Some(ID) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent) {
        if host.mod_screen() != Some(ID) {
            return;
        }
        let [_, _, sw, sh] = event.screen.rect;
        let mouse = event.screen.mouse;
        let mut s = self.state();
        let hits = layout(sw, sh);

        if let Some(idx) = s.dragging {
            for &(rect, hit) in &hits {
                if matches!(hit, Hit::Slider(j) if j == idx) {
                    let t = ((mouse[0] - rect[0] - 4.0) / (rect[2] - 8.0)).clamp(0.0, 1.0) as f64;
                    if idx == 0 {
                        s.cfg.animation_lod_distance = (8.0 + t * 120.0).round();
                    } else {
                        s.cfg.animation_rate_hz = (10.0 + t * 110.0).round();
                    }
                    s.dirty = true;
                }
            }
        }

        let [px, py, pw, ph] = panel_rect(sw, sh);
        event.draw.blur_region([px, py, pw, ph], 12.0, Some(18.0));
        draw_rect(&mut *event.draw, [px, py, pw, ph], 12.0, PANEL_BG);
        draw_outline(&mut *event.draw, [px, py, pw, ph], 12.0, ACCENT);
        event.draw.text("Entity Model Features (EMF)", [px + 18.0, py + 18.0], WHITE, false);
        event.draw.text("OptiFine CEM (.jem / .jpm) · Horizon Port · LGPL-3.0", [px + 18.0, py + 34.0], MUTED, false);
        draw_rect(&mut *event.draw, [px + 18.0, py + 52.0, pw - 36.0, 1.0], 0.0, BORDER);

        for (rect, hit) in hits {
            let [x, y, w, h] = rect;
            match hit {
                Hit::Close => {
                    draw_rect(&mut *event.draw, rect, 6.0, CARD_BG);
                    event.draw.text("X", [x + 8.0, y + 7.0], WHITE, false);
                }
                Hit::Toggle(k) => {
                    let on = toggle_value(&s.cfg, k);
                    let label = TOGGLES.iter().find(|t| t.0 == k).map(|t| t.1).unwrap_or(k);
                    draw_rect(&mut *event.draw, rect, 7.0, if on { ACCENT_DIM } else { CARD_BG });
                    draw_outline(&mut *event.draw, rect, 7.0, if on { ACCENT } else { BORDER });
                    event.draw.text(label, [x + 10.0, y + 10.0], if on { WHITE } else { MUTED }, false);
                    draw_rect(&mut *event.draw, [x + w - 28.0, y + 10.0, 18.0, 10.0], 5.0, if on { ACCENT } else { 0xFF33_404A });
                }
                Hit::Slider(i) => {
                    let (label, val, t) = if i == 0 {
                        ("LOD Distance", format!("{:.0} m", s.cfg.animation_lod_distance), (s.cfg.animation_lod_distance - 8.0) / 120.0)
                    } else {
                        ("Anim Rate", format!("{:.0} Hz", s.cfg.animation_rate_hz), (s.cfg.animation_rate_hz - 10.0) / 110.0)
                    };
                    event.draw.text(label, [x + 2.0, y + 2.0], WHITE, false);
                    let vw = event.draw.text_width(&val) as f32;
                    event.draw.text(&val, [x + w - vw - 2.0, y + 2.0], CYAN, false);
                    draw_rect(&mut *event.draw, [x + 2.0, y + 20.0, w - 4.0, 6.0], 3.0, 0xFF22_303A);
                    draw_rect(&mut *event.draw, [x + 2.0, y + 20.0, (w - 4.0) * t.clamp(0.0, 1.0) as f32, 6.0], 3.0, ACCENT);
                }
                Hit::Reload => {
                    draw_rect(&mut *event.draw, rect, 7.0, ACCENT);
                    let t = "Rescan CEM Packs";
                    let tw = event.draw.text_width(t) as f32;
                    event.draw.text(t, [x + (w - tw) * 0.5, y + 10.0], DARK, false);
                }
                Hit::RebindMenu => {
                    let t = if s.binding_menu {
                        "Press any key...".to_string()
                    } else {
                        format!("Open Key: {}", pretty_key(&s.cfg.menu_key))
                    };
                    draw_rect(&mut *event.draw, rect, 7.0, CARD_BG);
                    draw_outline(&mut *event.draw, rect, 7.0, if s.binding_menu { CYAN } else { BORDER });
                    let tw = event.draw.text_width(&t) as f32;
                    event.draw.text(&t, [x + (w - tw) * 0.5, y + 10.0], WHITE, false);
                }
            }
        }

        // Status footer
        draw_rect(&mut *event.draw, [px + 18.0, py + ph - 52.0, pw - 36.0, 34.0], 7.0, 0x2200_0000);
        event.draw.text(&s.status_note, [px + 28.0, py + ph - 40.0], CYAN, false);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent,
    ) -> Flow {
        if host.mod_screen() != Some(ID) || event.button != 0 {
            return Flow::Continue;
        }
        let [_, _, sw, sh] = event.screen.rect;
        let mouse = event.screen.mouse;
        let hits = layout(sw, sh);
        let mut close_now = false;
        let mut reload_now = false;
        {
            let mut s = self.state();
            for (rect, hit) in hits {
                if !inside(rect, mouse) {
                    continue;
                }
                match hit {
                    Hit::Close => close_now = true,
                    Hit::Toggle(k) => {
                        flip_toggle(&mut s.cfg, k);
                        s.dirty = true;
                    }
                    Hit::Slider(i) => s.dragging = Some(i),
                    Hit::Reload => reload_now = true,
                    Hit::RebindMenu => s.binding_menu = !s.binding_menu,
                }
                event.cancelled = true;
                break;
            }
        }
        if reload_now {
            let dir = host.instance_dir().to_path_buf();
            let mut s = self.state();
            s.registry.scan_instance(&dir);
            s.status_note = format!(
                "Reloaded {} .jem model(s), {} anim rule(s) from {} pack(s)",
                s.registry.models.len(),
                s.registry.animation_rules,
                s.registry.scanned_packs,
            );
        }
        if close_now {
            let mut s = self.state();
            s.dragging = None;
            s.binding_menu = false;
            s.pending_close = true;
        }
        Flow::Continue
    }

    fn screen_mouse_button_released_pre(
        &self,
        _: &dyn ClientHost,
        _: &mut ScreenMouseButtonReleasedPreEvent,
    ) -> Flow {
        self.state().dragging = None;
        Flow::Continue
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent,
    ) -> Flow {
        if host.mod_screen() != Some(ID) {
            return Flow::Continue;
        }
        let mut close_now = false;
        {
            let mut s = self.state();
            if s.binding_menu {
                s.binding_menu = false;
                if event.key != "key.keyboard.escape" {
                    s.cfg.menu_key = event.key.to_string();
                    s.new_menu_key = Some(s.cfg.menu_key.clone());
                    s.dirty = true;
                }
                event.cancelled = true;
                return Flow::Continue;
            }
            if event.key == "key.keyboard.escape" || event.key == s.cfg.menu_key {
                close_now = true;
                event.cancelled = true;
            }
        }
        if close_now {
            self.state().pending_close = true;
        }
        Flow::Continue
    }

    fn submit_custom_geometry(&self, host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>) {
        let s = self.state();
        if !s.cfg.enabled || (!s.cfg.debug_boxes && !s.cfg.debug_pivots) {
            return;
        }
        let Some(player) = host.local_player() else {
            return;
        };
        let Some(feet) = player.entity().position_at(host, event.view.partial_tick).or_else(|| player.entity().position(host)) else {
            return;
        };
        // Evaluate an example animation tick to verify live CEM expressions
        let age = (event.view.game_time as f64 + f64::from(event.view.partial_tick)) / 20.0;
        let mut ctx = expr::AnimContext::with_defaults(age, age * 1.4, 0.3, 0.0, 0.0);
        if s.cfg.allow_animations {
            for entity_id in s.registry.models.keys().take(4) {
                s.registry.evaluate_model(entity_id, &mut ctx);
            }
        }

        let mut lines = Vec::new();
        let d = WorldDepth::Tested;
        if s.cfg.debug_boxes {
            let (rx, rz, h) = (0.35, 0.35, 1.85);
            let p = |x: f64, y: f64, z: f64| [feet[0] + x, feet[1] + y, feet[2] + z];
            let edges = [
                (p(-rx, 0.0, -rz), p(rx, 0.0, -rz)),
                (p(rx, 0.0, -rz), p(rx, 0.0, rz)),
                (p(rx, 0.0, rz), p(-rx, 0.0, rz)),
                (p(-rx, 0.0, rz), p(-rx, 0.0, -rz)),
                (p(-rx, h, -rz), p(rx, h, -rz)),
                (p(rx, h, -rz), p(rx, h, rz)),
                (p(rx, h, rz), p(-rx, h, rz)),
                (p(-rx, h, rz), p(-rx, h, -rz)),
                (p(-rx, 0.0, -rz), p(-rx, h, -rz)),
                (p(rx, 0.0, -rz), p(rx, h, -rz)),
                (p(rx, 0.0, rz), p(rx, h, rz)),
                (p(-rx, 0.0, rz), p(-rx, h, rz)),
            ];
            for (a, b) in edges {
                lines.push(WorldLine::new(a, b, ACCENT, 1.6, d));
            }
        }
        if s.cfg.debug_pivots {
            let pv = [feet[0], feet[1] + 1.4, feet[2]];
            let r = 0.25;
            lines.push(WorldLine::new([pv[0] - r, pv[1], pv[2]], [pv[0] + r, pv[1], pv[2]], 0xFFFF_5555, 2.0, d));
            lines.push(WorldLine::new([pv[0], pv[1] - r, pv[2]], [pv[0], pv[1] + r, pv[2]], ACCENT, 2.0, d));
            lines.push(WorldLine::new([pv[0], pv[1], pv[2] - r], [pv[0], pv[1], pv[2] + r], CYAN, 2.0, d));
        }
        let usage = event.draw.usage();
        lines.truncate(usage.line_capacity.saturating_sub(usage.lines) as usize);
        if !lines.is_empty() {
            let _ = event.draw.lines(&lines);
        }
    }
}
