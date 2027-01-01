use std::path::PathBuf;

/// Persistent configuration for Entity Model Features (EMF).
/// Mirrors Traben-0's core EMF settings in `config/entity_model_features.txt`.
#[derive(Clone, Debug)]
pub struct EmfConfig {
    pub enabled: bool,
    pub allow_cem_models: bool,
    pub allow_animations: bool,
    pub allow_modded_models: bool,
    pub vanilla_model_physics: bool,
    pub debug_boxes: bool,
    pub debug_pivots: bool,
    pub show_hud_badge: bool,
    pub animation_lod_distance: f64,
    pub animation_rate_hz: f64,
    pub print_unknown_models: bool,
    pub force_override_reset: bool,
    pub menu_key: String,
}

impl Default for EmfConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            allow_cem_models: true,
            allow_animations: true,
            allow_modded_models: true,
            vanilla_model_physics: false,
            debug_boxes: false,
            debug_pivots: false,
            show_hud_badge: true,
            animation_lod_distance: 48.0,
            animation_rate_hz: 60.0,
            print_unknown_models: false,
            force_override_reset: false,
            menu_key: "key.keyboard.f7".to_string(),
        }
    }
}

impl EmfConfig {
    pub fn load(&mut self, path: &PathBuf) {
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let val = v.trim();
            match k.trim() {
                "enabled" => self.enabled = val == "true",
                "allow_cem_models" => self.allow_cem_models = val == "true",
                "allow_animations" => self.allow_animations = val == "true",
                "allow_modded_models" => self.allow_modded_models = val == "true",
                "vanilla_model_physics" => self.vanilla_model_physics = val == "true",
                "debug_boxes" => self.debug_boxes = val == "true",
                "debug_pivots" => self.debug_pivots = val == "true",
                "show_hud_badge" => self.show_hud_badge = val == "true",
                "print_unknown_models" => self.print_unknown_models = val == "true",
                "force_override_reset" => self.force_override_reset = val == "true",
                "animation_lod_distance" => {
                    if let Ok(n) = val.parse::<f64>() {
                        self.animation_lod_distance = n.clamp(8.0, 128.0);
                    }
                }
                "animation_rate_hz" => {
                    if let Ok(n) = val.parse::<f64>() {
                        self.animation_rate_hz = n.clamp(10.0, 120.0);
                    }
                }
                "menu_key" => {
                    if !val.is_empty() {
                        self.menu_key = val.to_string();
                    }
                }
                _ => {}
            }
        }
    }

    pub fn save(&self, path: &PathBuf) {
        let out = format!(
            "enabled={}\n\
allow_cem_models={}\n\
allow_animations={}\n\
allow_modded_models={}\n\
vanilla_model_physics={}\n\
debug_boxes={}\n\
debug_pivots={}\n\
show_hud_badge={}\n\
animation_lod_distance={:.1}\n\
animation_rate_hz={:.0}\n\
print_unknown_models={}\n\
force_override_reset={}\n\
menu_key={}\n",
            self.enabled,
            self.allow_cem_models,
            self.allow_animations,
            self.allow_modded_models,
            self.vanilla_model_physics,
            self.debug_boxes,
            self.debug_pivots,
            self.show_hud_badge,
            self.animation_lod_distance,
            self.animation_rate_hz,
            self.print_unknown_models,
            self.force_override_reset,
            self.menu_key,
        );
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, out);
    }
}
