//! Compositor detection, output parsing and commands for Hyprland and Niri.

use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, process::Command};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compositor {
    Hyprland,
    Niri,
}

impl Compositor {
    pub fn name(self) -> &'static str {
        match self {
            Self::Hyprland => "Hyprland",
            Self::Niri => "Niri",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mode {
    pub width: i32,
    pub height: i32,
    pub refresh: f64,
}

impl Mode {
    /// Parses `1920x1080@60.00Hz`.
    fn parse(text: &str) -> Option<Self> {
        let (size, refresh) = text.trim().split_once('@')?;
        let (width, height) = size.split_once('x')?;
        Some(Self {
            width: width.parse().ok()?,
            height: height.parse().ok()?,
            refresh: refresh.trim_end_matches("Hz").parse().ok()?,
        })
    }

    /// The form both compositors accept. Niri matches all three decimals.
    pub fn label(&self) -> String {
        format!("{}x{}@{:.3}", self.width, self.height, self.refresh)
    }

    pub fn same_as(&self, other: &Self) -> bool {
        self.width == other.width
            && self.height == other.height
            && (self.refresh - other.refresh).abs() < 0.02
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Monitor {
    pub name: String,
    pub description: String,
    pub mode: Mode,
    pub modes: Vec<Mode>,
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    pub enabled: bool,
    /// Rotated by 90 or 270 degrees: width and height are swapped on the desktop.
    pub rotated: bool,
    /// Name of the output this one mirrors (Hyprland only).
    pub mirror: Option<String>,
    /// Hyprland settings that a new monitor rule would otherwise reset.
    pub hypr: HyprExtra,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HyprExtra {
    transform: i32,
    vrr: bool,
    ten_bit: bool,
    color: String,
}

impl Monitor {
    /// Size on the desktop, in the same logical pixels as `x` and `y`.
    pub fn logical_size(&self) -> (i32, i32) {
        let scale = if self.scale > 0.0 { self.scale } else { 1.0 };
        let w = (f64::from(self.mode.width) / scale).round() as i32;
        let h = (f64::from(self.mode.height) / scale).round() as i32;
        if self.rotated {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// Whether the output has a place of its own on the desktop.
    pub fn arranged(&self) -> bool {
        self.enabled && self.mirror.is_none()
    }

    fn overlaps(&self, x: i32, y: i32, (w, h): (i32, i32)) -> bool {
        let (ow, oh) = self.logical_size();
        x < self.x + ow && self.x < x + w && y < self.y + oh && self.y < y + h
    }
}

/// Nearest position to `target` that overlaps no other display. Edges closer
/// than `snap` logical pixels are aligned. Niri ignores overlapping positions.
fn free_position(target: &Monitor, others: &[&Monitor], snap: i32) -> (i32, i32) {
    let (w, h) = target.logical_size();
    let mut xs = vec![(target.x, snap)];
    let mut ys = vec![(target.y, snap)];
    for other in others {
        let (ow, oh) = other.logical_size();
        for x in [other.x - w, other.x, other.x + ow - w, other.x + ow] {
            xs.push((x, (x - target.x).abs()));
        }
        for y in [other.y - h, other.y, other.y + oh - h, other.y + oh] {
            ys.push((y, (y - target.y).abs()));
        }
    }
    xs.iter()
        .flat_map(|x| ys.iter().map(move |y| (x.0, y.0, x.1 + y.1)))
        .filter(|&(x, y, _)| !others.iter().any(|o| o.overlaps(x, y, (w, h))))
        .min_by_key(|&(_, _, cost)| cost)
        .map_or((target.x, target.y), |(x, y, _)| (x, y))
}

/// Every display to configure so that `target` gets its new settings. The others
/// are included because those placed automatically move when one is pinned.
/// `target` always comes first.
pub fn plan(current: &[Monitor], target: &Monitor, snap: i32) -> Vec<Monitor> {
    let mut target = target.clone();
    let mut others: Vec<Monitor> = current
        .iter()
        .filter(|m| m.arranged() && m.name != target.name)
        .cloned()
        .collect();
    if !target.arranged() {
        return vec![target];
    }
    if let Some(old) = current.iter().find(|m| m.name == target.name) {
        if (old.x, old.y) == (target.x, target.y) {
            // Resized in place: keep the displays to the right and below attached.
            let (old_w, old_h) = old.logical_size();
            let (w, h) = target.logical_size();
            for other in &mut others {
                if other.x >= old.x + old_w {
                    other.x += w - old_w;
                }
                if other.y >= old.y + old_h {
                    other.y += h - old_h;
                }
            }
        }
    }
    (target.x, target.y) = free_position(&target, &others.iter().collect::<Vec<_>>(), snap);
    others.insert(0, target);
    others
}

/// Compositors to try, best match first. Both variables can be set at once: in a
/// nested session, or when one leaks from an earlier session of the same user.
fn candidates(desktop: &str, hyprland: bool, niri: bool) -> Vec<Compositor> {
    let mut found = Vec::new();
    if hyprland {
        found.push(Compositor::Hyprland);
    }
    if niri {
        found.push(Compositor::Niri);
    }
    let desktop = desktop.to_lowercase();
    found.sort_by_key(|c| !desktop.contains(&c.name().to_lowercase()));
    found
}

/// Reads the outputs of the running compositor. `Err(None)` means there is none.
pub fn read() -> Result<(Compositor, Vec<Monitor>), Option<String>> {
    let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let mut first_error = None;
    for compositor in candidates(
        &desktop,
        set("HYPRLAND_INSTANCE_SIGNATURE"),
        set("NIRI_SOCKET"),
    ) {
        let monitors = match compositor {
            Compositor::Hyprland => {
                run("hyprctl", &["monitors", "all", "-j"]).and_then(|s| parse_hyprland(&s))
            }
            Compositor::Niri => {
                run("niri", &["msg", "--json", "outputs"]).and_then(|s| parse_niri(&s))
            }
        };
        match monitors {
            Ok(monitors) => return Ok((compositor, monitors)),
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    Err(first_error)
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() {
        return Ok(stdout);
    }
    // hyprctl reports some errors on stdout.
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    Err(match (stderr.is_empty(), stdout.is_empty()) {
        (false, _) => stderr,
        (true, false) => stdout,
        (true, true) => format!("{program}: {}", out.status),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HyprMonitor {
    #[serde(default)]
    id: i64,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    width: i32,
    #[serde(default)]
    height: i32,
    #[serde(default)]
    refresh_rate: f64,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default = "one")]
    scale: f64,
    #[serde(default)]
    transform: i32,
    #[serde(default)]
    vrr: bool,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    mirror_of: String,
    #[serde(default)]
    current_format: String,
    #[serde(default)]
    color_management_preset: String,
    #[serde(default)]
    available_modes: Vec<String>,
}

fn one() -> f64 {
    1.0
}

fn parse_hyprland(json: &str) -> Result<Vec<Monitor>, String> {
    let raw: Vec<HyprMonitor> = serde_json::from_str(json).map_err(|e| format!("hyprctl: {e}"))?;
    let names: BTreeMap<String, String> = raw
        .iter()
        .map(|m| (m.id.to_string(), m.name.clone()))
        .collect();
    Ok(raw
        .into_iter()
        .map(|m| {
            let mut modes: Vec<Mode> = Vec::new();
            for mode in m.available_modes.iter().filter_map(|s| Mode::parse(s)) {
                if !modes.contains(&mode) {
                    modes.push(mode);
                }
            }
            let current = Mode {
                width: m.width,
                height: m.height,
                refresh: m.refresh_rate,
            };
            // The current rate has more decimals than the listed ones.
            let mode = modes
                .iter()
                .copied()
                .find(|mode| mode.same_as(&current))
                .unwrap_or(current);
            let mirror = match m.mirror_of.as_str() {
                "" | "none" => None,
                id => Some(names.get(id).cloned().unwrap_or_else(|| id.to_string())),
            };
            Monitor {
                name: m.name,
                description: m.description,
                mode,
                modes,
                x: m.x,
                y: m.y,
                scale: m.scale,
                enabled: !m.disabled,
                rotated: m.transform % 2 == 1,
                mirror,
                hypr: HyprExtra {
                    transform: m.transform,
                    vrr: m.vrr,
                    ten_bit: m.current_format.contains("2101010"),
                    color: m.color_management_preset,
                },
            }
        })
        .collect())
}

fn parse_niri(json: &str) -> Result<Vec<Monitor>, String> {
    let raw: BTreeMap<String, Value> =
        serde_json::from_str(json).map_err(|e| format!("niri: {e}"))?;
    Ok(raw
        .into_iter()
        .map(|(name, v)| {
            let modes: Vec<Mode> = v["modes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|m| Mode {
                    width: m["width"].as_i64().unwrap_or(0) as i32,
                    height: m["height"].as_i64().unwrap_or(0) as i32,
                    refresh: m["refresh_rate"].as_f64().unwrap_or(0.0) / 1000.0,
                })
                .collect();
            let mode = v["current_mode"]
                .as_u64()
                .and_then(|i| modes.get(i as usize))
                .copied()
                .unwrap_or_default();
            let text = |key: &str| v[key].as_str().unwrap_or("").to_string();
            // `logical` is null while the output is off.
            let logical = &v["logical"];
            let transform = logical["transform"].as_str().unwrap_or("");
            Monitor {
                name,
                description: format!("{} {}", text("make"), text("model"))
                    .trim()
                    .to_string(),
                mode,
                modes,
                x: logical["x"].as_i64().unwrap_or(0) as i32,
                y: logical["y"].as_i64().unwrap_or(0) as i32,
                scale: logical["scale"].as_f64().unwrap_or(1.0),
                enabled: logical.is_object(),
                rotated: transform.ends_with("90") || transform.ends_with("270"),
                mirror: None,
                hypr: HyprExtra::default(),
            }
        })
        .collect())
}

/// Applies a plan made by [`plan`]. `current` is the state it was made from.
pub fn apply(compositor: Compositor, current: &[Monitor], plan: &[Monitor]) -> Result<(), String> {
    match compositor {
        Compositor::Hyprland => apply_hyprland(plan),
        Compositor::Niri => niri_commands(current, plan).iter().try_for_each(|args| {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let reply = run("niri", &args)?;
            // Niri exits with 0 for an unknown output too.
            if reply.contains("is not connected") {
                return Err(reply);
            }
            Ok(())
        }),
    }
}

/// hyprctl can exit with 0 on failure: only the reply `ok` means success.
fn hyprctl(args: &[&str]) -> Result<(), String> {
    match run("hyprctl", args)? {
        reply if reply == "ok" => Ok(()),
        reply if reply.is_empty() => Err("hyprctl: no reply".into()),
        reply => Err(reply),
    }
}

fn apply_hyprland(plan: &[Monitor]) -> Result<(), String> {
    // Lua configuration first; releases that still use hyprland.conf need `keyword`.
    let rules: Vec<String> = plan.iter().map(lua_rule).collect();
    let Err(lua_error) = hyprctl(&["eval", &rules.join(" ")]) else {
        return Ok(());
    };
    for monitor in plan {
        if let Err(e) = hyprctl(&["keyword", "monitor", &keyword_rule(monitor)]) {
            let no_eval = lua_error.contains("unknown request");
            return Err(if no_eval { e } else { lua_error });
        }
    }
    Ok(())
}

fn lua_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

// Rules are complete on purpose: a display that only matched the fallback rule
// (`output = ""`) takes defaults, not the fallback, for whatever is left out.
fn lua_rule(m: &Monitor) -> String {
    let mut rule = format!(
        "hl.monitor({{ output = {}, mode = \"{}\", position = \"{}x{}\", scale = {}, transform = {}",
        lua_string(&m.name), m.mode.label(), m.x, m.y, m.scale, m.hypr.transform
    );
    if m.hypr.ten_bit {
        rule += ", bitdepth = 10";
    }
    if !matches!(m.hypr.color.as_str(), "" | "srgb") {
        rule += &format!(", cm = {}", lua_string(&m.hypr.color));
    }
    if m.hypr.vrr {
        rule += ", vrr = 1";
    }
    if let Some(mirror) = &m.mirror {
        rule += &format!(", mirror = {}", lua_string(mirror));
    }
    rule + " })"
}

fn keyword_rule(m: &Monitor) -> String {
    let mut rule = format!(
        "{},{},{}x{},{},transform,{}",
        m.name,
        m.mode.label(),
        m.x,
        m.y,
        m.scale,
        m.hypr.transform
    );
    if m.hypr.ten_bit {
        rule += ",bitdepth,10";
    }
    if !matches!(m.hypr.color.as_str(), "" | "srgb") {
        rule += &format!(",cm,{}", m.hypr.color);
    }
    if m.hypr.vrr {
        rule += ",vrr,1";
    }
    if let Some(mirror) = &m.mirror {
        rule += &format!(",mirror,{mirror}");
    }
    rule
}

fn niri_commands(current: &[Monitor], plan: &[Monitor]) -> Vec<Vec<String>> {
    let output = |m: &Monitor, args: &[&str]| -> Vec<String> {
        ["msg", "output", &m.name]
            .iter()
            .chain(args)
            .map(|s| s.to_string())
            .collect()
    };
    let mut commands = Vec::new();
    for m in plan {
        let old = current.iter().find(|old| old.name == m.name);
        if old.is_none_or(|old| old.mode != m.mode) {
            commands.push(output(m, &["mode", &m.mode.label()]));
        }
        if old.is_none_or(|old| old.scale != m.scale) {
            commands.push(output(m, &["scale", &m.scale.to_string()]));
        }
    }
    // Positions last, once sizes are final. `--` lets negative coordinates through.
    for m in plan {
        let (x, y) = (m.x.to_string(), m.y.to_string());
        commands.push(output(m, &["position", "set", "--", &x, &y]));
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str, x: i32, y: i32, w: i32, h: i32) -> Monitor {
        Monitor {
            name: name.into(),
            mode: Mode {
                width: w,
                height: h,
                refresh: 60.0,
            },
            x,
            y,
            scale: 1.0,
            enabled: true,
            ..Default::default()
        }
    }

    #[test]
    fn parses_hyprland() {
        let json = r#"[
            {"id":0,"name":"eDP-1","width":2560,"height":1600,"refreshRate":60.002,"x":0,"y":0,
             "scale":1.25,"transform":1,"vrr":true,"disabled":false,"mirrorOf":"none",
             "currentFormat":"XRGB2101010","colorManagementPreset":"srgb",
             "availableModes":["2560x1600@165.00Hz","2560x1600@60.00Hz","2560x1600@60.00Hz"]},
            {"id":1,"name":"DP-1","width":1920,"height":1080,"refreshRate":60.0,"disabled":true,
             "mirrorOf":"0","availableModes":[]}]"#;
        let m = parse_hyprland(json).unwrap();
        assert_eq!(m[0].modes.len(), 2);
        assert_eq!(m[0].mode, m[0].modes[1]);
        assert_eq!(m[0].logical_size(), (1280, 2048));
        assert_eq!(
            lua_rule(&m[0]),
            r#"hl.monitor({ output = "eDP-1", mode = "2560x1600@60.000", position = "0x0", scale = 1.25, transform = 1, bitdepth = 10, vrr = 1 })"#
        );
        assert_eq!(
            keyword_rule(&m[0]),
            "eDP-1,2560x1600@60.000,0x0,1.25,transform,1,bitdepth,10,vrr,1"
        );
        assert!(!m[1].enabled);
        assert_eq!(m[1].mirror.as_deref(), Some("eDP-1"));
    }

    #[test]
    fn parses_niri() {
        let json = r#"{
            "DP-1":{"name":"DP-1","make":"Dell","model":"U27","modes":[
                {"width":3840,"height":2160,"refresh_rate":59997,"is_preferred":true},
                {"width":1920,"height":1080,"refresh_rate":60000,"is_preferred":false}],
                "current_mode":0,"logical":{"x":-1440,"y":10,"width":1440,"height":2560,"scale":1.5,"transform":"Flipped90"}},
            "HDMI-A-1":{"name":"HDMI-A-1","make":"LG","model":"TV","modes":[],"current_mode":null,"logical":null}}"#;
        let m = parse_niri(json).unwrap();
        assert_eq!(m[0].mode.label(), "3840x2160@59.997");
        assert_eq!(
            (m[0].x, m[0].y, m[0].logical_size()),
            (-1440, 10, (1440, 2560))
        );
        assert_eq!(m[0].description, "Dell U27");
        assert!(m[0].enabled && !m[1].enabled);
    }

    #[test]
    fn prefers_the_current_desktop() {
        use Compositor::*;
        assert_eq!(candidates("niri", true, true), [Niri, Hyprland]);
        assert_eq!(candidates("Hyprland", true, true), [Hyprland, Niri]);
        assert_eq!(candidates("", false, true), [Niri]);
        assert!(candidates("GNOME", false, false).is_empty());
    }

    #[test]
    fn plan_snaps_and_never_overlaps() {
        let current = [
            monitor("A", 0, 0, 1920, 1080),
            monitor("B", 1920, 0, 1280, 720),
        ];
        let mut b = current[1].clone();
        (b.x, b.y) = (1950, 12);
        let snapped = plan(&current, &b, 50);
        assert_eq!((snapped[0].x, snapped[0].y), (1920, 0));
        (b.x, b.y) = (2500, 450);
        assert_eq!(
            (plan(&current, &b, 50)[0].x, plan(&current, &b, 50)[0].y),
            (2500, 450)
        );
        (b.x, b.y) = (-1200, 5);
        assert_eq!(
            (plan(&current, &b, 50)[0].x, plan(&current, &b, 50)[0].y),
            (-1280, 0)
        );
        (b.x, b.y) = (300, 200);
        let p = plan(&current, &b, 0);
        assert!(!p[1].overlaps(p[0].x, p[0].y, p[0].logical_size()));
    }

    #[test]
    fn plan_keeps_neighbours_attached_when_resizing() {
        let current = [
            monitor("A", 0, 0, 1920, 1080),
            monitor("B", 1920, 0, 1280, 720),
        ];
        let mut a = current[0].clone();
        a.scale = 1.5;
        assert_eq!(plan(&current, &a, 0)[1].x, 1280);
        a.scale = 0.5;
        assert_eq!(plan(&current, &a, 0)[1].x, 3840);
    }

    #[test]
    fn niri_sends_only_changes_and_escapes_negatives() {
        let current = [monitor("A", 0, 0, 1920, 1080)];
        let mut a = current[0].clone();
        a.x = -5;
        assert_eq!(
            niri_commands(&current, &[a.clone()]),
            [["msg", "output", "A", "position", "set", "--", "-5", "0"]]
        );
        a.scale = 1.25;
        assert_eq!(
            niri_commands(&current, &[a])[0],
            ["msg", "output", "A", "scale", "1.25"]
        );
    }
}
