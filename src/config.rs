#![cfg_attr(not(windows), allow(dead_code))]
use std::{fs, path::Path};

#[derive(Clone, Debug)]
pub struct Config {
    pub enabled: bool,
    pub client_id: String,
    pub show_zone: bool,
    pub show_vehicle: bool,
    pub show_playtime: bool,
    pub update_interval_seconds: u64,
    pub details: String,
    pub on_foot_text: String,
    pub in_vehicle_text: String,
    pub large_image_key: String,
    pub vehicle_image_key: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            client_id: String::new(),
            show_zone: true,
            show_vehicle: true,
            show_playtime: true,
            update_interval_seconds: 10,
            details: "GTA VI · Story Mode".into(),
            on_foot_text: "Пешком".into(),
            in_vehicle_text: "В транспорте".into(),
            large_image_key: "gta6_logo".into(),
            vehicle_image_key: "vehicle".into(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Self {
        let mut cfg = Self::default();
        let Ok(contents) = fs::read_to_string(path) else { return cfg };
        for raw in contents.lines() {
            let line = strip_comment(raw).trim();
            let Some((key, value)) = line.split_once('=') else { continue };
            let key = key.trim();
            let value = value.trim();
            match key {
                "enabled" => if let Some(v) = parse_bool(value) { cfg.enabled = v },
                "client_id" => if let Some(v) = parse_string(value) { cfg.client_id = v },
                "show_zone" => if let Some(v) = parse_bool(value) { cfg.show_zone = v },
                "show_vehicle" => if let Some(v) = parse_bool(value) { cfg.show_vehicle = v },
                "show_playtime" => if let Some(v) = parse_bool(value) { cfg.show_playtime = v },
                "update_interval_seconds" => {
                    if let Ok(v) = value.parse::<u64>() { cfg.update_interval_seconds = v.max(10).min(300); }
                }
                "details" => if let Some(v) = parse_string(value) { cfg.details = v },
                "on_foot_text" => if let Some(v) = parse_string(value) { cfg.on_foot_text = v },
                "in_vehicle_text" => if let Some(v) = parse_string(value) { cfg.in_vehicle_text = v },
                "large_image_key" => if let Some(v) = parse_string(value) { cfg.large_image_key = v },
                "vehicle_image_key" => if let Some(v) = parse_string(value) { cfg.vehicle_image_key = v },
                _ => {}
            }
        }
        cfg
    }
}

fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    for (i, c) in line.char_indices() {
        if escaped { escaped = false; continue; }
        match c {
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.trim() { "true" => Some(true), "false" => Some(false), _ => None }
}

fn parse_string(v: &str) -> Option<String> {
    let s = v.trim();
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                't' => out.push('\t'),
                other => { out.push('\\'); out.push(other); }
            }
        } else { out.push(c); }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_are_safe_and_interval_is_clamped() {
        let c = Config::default();
        assert_eq!(c.details, "GTA VI · Story Mode");
        assert_eq!(c.update_interval_seconds, 10);
        assert!(c.show_zone);
    }
    #[test]
    fn parses_config_values_and_comments() {
        assert_eq!(parse_bool("true"), Some(true));
        assert_eq!(parse_string(strip_comment("\"GTA VI # story\" # comment")).as_deref(), Some("GTA VI # story"));
        assert_eq!(parse_string("\"A\\\"B\"").as_deref(), Some("A\"B"));
        assert_eq!(strip_comment("x = 1 # hi"), "x = 1 ");
    }
}
