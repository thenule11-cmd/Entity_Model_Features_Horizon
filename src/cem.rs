use crate::expr::{eval_expr, AnimContext};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A single cuboid box inside a `.jem` / `.jpm` custom entity model.
#[derive(Clone, Debug)]
pub struct CemBox {
    pub coordinates: [f64; 6], // [x, y, z, width, height, depth]
    pub uv_offset: [f64; 2],
    pub size_add: f64,
}

/// An animation assignment line (`part.rx = sin(age * 0.2) * 0.4`).
#[derive(Clone, Debug)]
pub struct CemAnimRule {
    pub target: String,
    pub expression: String,
}

/// A parsed model part inside a Custom Entity Model (`.jem` / `.jpm`).
#[derive(Clone, Debug, Default)]
pub struct CemPart {
    pub id: String,
    pub attach: bool,
    pub translate: [f64; 3],
    pub rotate: [f64; 3],
    pub mirror_texture: bool,
    pub boxes: Vec<CemBox>,
    pub submodels: Vec<CemPart>,
    pub animations: Vec<CemAnimRule>,
}

/// Loaded Custom Entity Model descriptor.
#[derive(Clone, Debug)]
pub struct CemModel {
    pub entity_id: String,
    pub source_path: PathBuf,
    pub texture: Option<String>,
    pub texture_size: [f64; 2],
    pub shadow_size: f64,
    pub parts: Vec<CemPart>,
}

/// Runtime registry of `.jem` / `.jpm` models discovered under `resourcepacks/*/assets/minecraft/optifine/cem/`.
#[derive(Default)]
pub struct CemRegistry {
    pub models: HashMap<String, CemModel>,
    pub scanned_packs: usize,
    pub animation_rules: usize,
}

impl CemRegistry {
    pub fn scan_instance(&mut self, instance_dir: &Path) {
        self.models.clear();
        self.scanned_packs = 0;
        self.animation_rules = 0;

        let packs_dir = instance_dir.join("resourcepacks");
        let Ok(entries) = std::fs::read_dir(&packs_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let root = entry.path();
            if !root.is_dir() {
                continue;
            }
            self.scanned_packs += 1;
            let cem_dir = root.join("assets").join("minecraft").join("optifine").join("cem");
            if cem_dir.is_dir() {
                self.scan_dir(&cem_dir);
            }
        }
    }

    fn scan_dir(&mut self, dir: &Path) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                self.scan_dir(&path);
                continue;
            }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if ext.eq_ignore_ascii_case("jem") {
                if let Ok(raw) = std::fs::read_to_string(&path) {
                    let entity = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("unknown")
                        .to_lowercase();
                    let model = parse_jem_summary(&entity, path.clone(), &raw);
                    self.animation_rules += model
                        .parts
                        .iter()
                        .map(|p| count_animations(p))
                        .sum::<usize>();
                    self.models.insert(entity, model);
                }
            }
        }
    }

    /// Evaluates a model's animation rules into a variable map for the given entity state.
    pub fn evaluate_model(&self, entity_id: &str, ctx: &mut AnimContext) {
        let Some(model) = self.models.get(entity_id) else {
            return;
        };
        for part in &model.parts {
            eval_part_animations(part, ctx);
        }
    }
}

fn count_animations(part: &CemPart) -> usize {
    part.animations.len() + part.submodels.iter().map(count_animations).sum::<usize>()
}

fn eval_part_animations(part: &CemPart, ctx: &mut AnimContext) {
    for rule in &part.animations {
        let val = eval_expr(&rule.expression, ctx);
        ctx.set(rule.target.clone(), val);
    }
    for sub in &part.submodels {
        eval_part_animations(sub, ctx);
    }
}

/// Lightweight dependency-free `.jem` parser extracting key metadata, texture size,
/// shadow size, part names, box counts, and animation expression rules.
pub fn parse_jem_summary(entity_id: &str, source_path: PathBuf, raw: &str) -> CemModel {
    let texture = extract_string_field(raw, "texture");
    let shadow_size = extract_number_field(raw, "shadowSize").unwrap_or(0.5);
    let texture_size = extract_pair_field(raw, "textureSize").unwrap_or([64.0, 32.0]);
    let mut parts = Vec::new();
    let mut current: Option<CemPart> = None;
    let mut in_animations = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.contains("\"animations\"") {
            in_animations = true;
            continue;
        }
        if in_animations && trimmed.starts_with(']') {
            in_animations = false;
            continue;
        }
        if let Some(name) = extract_string_field(trimmed, "part") {
            if let Some(prev) = current.take() {
                parts.push(prev);
            }
            current = Some(CemPart { id: name, ..CemPart::default() });
            continue;
        }
        if let Some(ref mut part) = current {
            if in_animations {
                if let Some((lhs, rhs)) = split_json_kv(trimmed) {
                    if !lhs.is_empty() && !rhs.is_empty() {
                        part.animations.push(CemAnimRule {
                            target: lhs,
                            expression: rhs,
                        });
                    }
                }
            } else if trimmed.contains("\"coordinates\"") {
                let coords = extract_numbers(trimmed);
                if coords.len() >= 6 {
                    part.boxes.push(CemBox {
                        coordinates: [coords[0], coords[1], coords[2], coords[3], coords[4], coords[5]],
                        uv_offset: [0.0, 0.0],
                        size_add: 0.0,
                    });
                }
            }
        }
    }
    if let Some(last) = current {
        parts.push(last);
    }

    CemModel {
        entity_id: entity_id.to_string(),
        source_path,
        texture,
        texture_size,
        shadow_size,
        parts,
    }
}

fn extract_string_field(line: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = line.find(&needle)?;
    let rest = line[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_number_field(raw: &str, key: &str) -> Option<f64> {
    let needle = format!("\"{key}\"");
    let pos = raw.find(&needle)?;
    let rest = raw[pos + needle.len()..].trim_start().strip_prefix(':')?.trim_start();
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    token.parse::<f64>().ok()
}

fn extract_pair_field(raw: &str, key: &str) -> Option<[f64; 2]> {
    let needle = format!("\"{key}\"");
    let pos = raw.find(&needle)?;
    let nums = extract_numbers(&raw[pos..]);
    (nums.len() >= 2).then(|| [nums[0], nums[1]])
}

fn extract_numbers(s: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' || c == '-' {
            cur.push(c);
        } else if !cur.is_empty() {
            if let Ok(v) = cur.parse::<f64>() {
                out.push(v);
            }
            cur.clear();
        }
    }
    if !cur.is_empty() {
        if let Ok(v) = cur.parse::<f64>() {
            out.push(v);
        }
    }
    out
}

fn split_json_kv(line: &str) -> Option<(String, String)> {
    let clean = line.trim().trim_end_matches(',');
    let (k, v) = clean.split_once(':')?;
    let key = k.trim().trim_matches('"').to_string();
    let val = v.trim().trim_matches('"').to_string();
    Some((key, val))
}
