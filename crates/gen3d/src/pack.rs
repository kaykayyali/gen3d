//! Declarative asset-pack builder (`gen3d pack check|build <manifest.yaml>`).
//! Builds all assets & variants in a pack manifest, compiles one shared Palette Gradient Atlas
//! per theme (with identical UV cell coordinates across themes), writes Godot 4 shader + materials
//! + external-URI `.glb` meshes + `catalog.json`.
use crate::{build, level, scene};
use serde::Deserialize;
use serde_json::{json, Value};
use shape::{atlas, quality, style::ArtStyle, Material};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackManifest {
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_grid")]
    pub grid_mm: Vec<f64>,
    #[serde(default = "default_atlas_size")]
    pub atlas_size: usize,
    #[serde(default = "default_theme_name")]
    pub default_theme: String,
    #[serde(default)]
    pub themes: BTreeMap<String, ThemeYaml>,
    pub assets: Vec<AssetYaml>,
}

fn default_version() -> String { "1.0.0".into() }
fn default_grid() -> Vec<f64> { vec![4000.0, 250.0, 3600.0] }
fn default_atlas_size() -> usize { 512 }
fn default_theme_name() -> String { "default".into() }

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeYaml {
    #[serde(default)]
    pub saturation: Option<f64>,
    #[serde(default)]
    pub brightness: Option<f64>,
    #[serde(default)]
    pub overrides: HashMap<String, [f64; 3]>,
}

impl ThemeYaml {
    fn to_spec(&self) -> atlas::ThemeSpec {
        atlas::ThemeSpec {
            saturation: self.saturation,
            brightness: self.brightness,
            overrides: self.overrides.clone(),
            exact: false,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetYaml {
    pub id: String,
    #[serde(default = "default_category")]
    pub category: String,
    pub gen: String,
    #[serde(default)]
    pub condition: Value,
    #[serde(default)]
    pub spec: Option<Value>,
    #[serde(default)]
    pub base_spec: Option<Value>,
    #[serde(default)]
    pub variants: BTreeMap<String, Value>,
}

fn default_category() -> String { "general".into() }

struct Expanded {
    id: String,
    category: String,
    gen: String,
    condition: Value,
    spec: Value,
}

fn merge_json(base: &mut Value, over: &Value) {
    if let (Some(bo), Some(oo)) = (base.as_object_mut(), over.as_object()) {
        for (k, v) in oo {
            match bo.get_mut(k) {
                Some(bv) if bv.is_object() && v.is_object() => merge_json(bv, v),
                _ => { bo.insert(k.clone(), v.clone()); }
            }
        }
    } else {
        *base = over.clone();
    }
}

fn expand(manifest: &PackManifest, only: Option<&str>) -> Vec<Expanded> {
    let mut out = vec![];
    for a in &manifest.assets {
        if a.variants.is_empty() {
            let id = a.id.clone();
            if only.is_some_and(|p| !id.starts_with(p)) { continue; }
            let spec = a.spec.clone().or_else(|| a.base_spec.clone()).unwrap_or_else(|| json!({}));
            out.push(Expanded { id, category: a.category.clone(), gen: a.gen.clone(), condition: a.condition.clone(), spec });
        } else {
            let base = a.base_spec.clone().or_else(|| a.spec.clone()).unwrap_or_else(|| json!({}));
            for (vname, vspec) in &a.variants {
                let id = format!("{}_{}", a.id, vname);
                if only.is_some_and(|p| !id.starts_with(p)) { continue; }
                let mut merged = base.clone();
                merge_json(&mut merged, vspec);
                out.push(Expanded { id, category: a.category.clone(), gen: a.gen.clone(), condition: a.condition.clone(), spec: merged });
            }
        }
    }
    out
}

fn godot_shader_source() -> &'static str {
    r#"shader_type spatial;
render_mode blend_mix, depth_draw_opaque, cull_back;

uniform sampler2D albedo_tex : source_color, filter_linear, repeat_disable;
uniform sampler2D mr_tex : hint_default_white, filter_linear, repeat_disable;

// 0 = realistic, 1 = styled, 2 = cartoony (cel-stepped lighting)
uniform int style_mode : hint_range(0, 2) = 1;
uniform float edge_lift : hint_range(0.0, 0.5) = 0.14;
uniform float cavity_strength : hint_range(0.0, 0.8) = 0.28;
uniform float ground_ao : hint_range(0.0, 0.6) = 0.16;
uniform float wear_strength : hint_range(0.0, 1.0) = 0.35;
uniform float cel_steps : hint_range(2.0, 6.0) = 3.0;

// Packed from glTF TEXCOORD_2 (CUSTOM0.xy: convex_edge, cavity_ao)
// and TEXCOORD_3 (CUSTOM0.zw: normalized height, wear_weight).
// Keeps COLOR_0 clean and TEXCOORD_1 free for LightmapGI.
varying vec4 gen3d_mask;

void vertex() {
	gen3d_mask = CUSTOM0;
}

void fragment() {
	vec3 base = texture(albedo_tex, UV).rgb;
	vec3 mr = texture(mr_tex, UV).rgb;

	float convex_edge = clamp(gen3d_mask.x, 0.0, 1.0);
	float cavity = clamp(gen3d_mask.y, 0.0, 1.0);
	float height_n = clamp(gen3d_mask.z, 0.0, 1.0);
	float wear_w = clamp(gen3d_mask.w, 0.0, 1.0);

	float edge_amt = convex_edge * wear_w * edge_lift;
	float cav_amt = cavity * cavity_strength;
	float bot_amt = (1.0 - smoothstep(0.0, 0.18, height_n)) * ground_ao;

	if (style_mode == 0) {
		// Realistic tint + subtle edge wear & grounded dirt
		base = mix(base, base * 1.18 + vec3(0.04), edge_amt * wear_strength * 2.0);
		base *= (1.0 - cav_amt * 0.85 - bot_amt);
	} else if (style_mode == 1) {
		// Styled faceted low-poly look: crisp lifted edges, clean crevices
		base *= (1.0 + edge_amt - cav_amt * 0.65 - bot_amt * 0.65);
	} else {
		// Cartoony: bold rim lift and darker graphic creases
		base *= (1.0 + edge_amt * 1.35 - cav_amt * 0.90 - bot_amt * 0.50);
	}

	ALBEDO = clamp(base, vec3(0.0), vec3(1.0));
	ROUGHNESS = clamp(mr.g + cavity * 0.10 * wear_strength, 0.04, 1.0);
	METALLIC = clamp(mr.b, 0.0, 1.0);
	AO = clamp(1.0 - cav_amt * 0.75, 0.15, 1.0);
}

void light() {
	float ndl = max(dot(NORMAL, LIGHT), 0.0);
	if (style_mode == 2) {
		float stepped = floor(ndl * cel_steps + 0.35) / cel_steps;
		float band = mix(0.28, 1.0, clamp(stepped, 0.0, 1.0));
		DIFFUSE_LIGHT += ALBEDO * LIGHT_COLOR * ATTENUATION * band;
	} else {
		DIFFUSE_LIGHT += ALBEDO * LIGHT_COLOR * ATTENUATION * ndl;
	}
}
"#
}

fn godot_material_tres(style: ArtStyle, theme: &str) -> String {
    let mode = match style { ArtStyle::Realistic => 0, ArtStyle::Styled => 1, ArtStyle::Cartoony => 2 };
    let (edge_lift, cavity, ground_ao, wear) = match style {
        ArtStyle::Realistic => (0.16, 0.32, 0.22, 0.55),
        ArtStyle::Styled => (0.14, 0.26, 0.16, 0.35),
        ArtStyle::Cartoony => (0.20, 0.38, 0.12, 0.20),
    };
    format!(
        "[gd_resource type=\"ShaderMaterial\" load_steps=4 format=3]\n\n\
[ext_resource type=\"Shader\" path=\"../shaders/gen3d_pack.gdshader\" id=\"1\"]\n\
[ext_resource type=\"Texture2D\" path=\"../textures/palette_{theme}_albedo.png\" id=\"2\"]\n\
[ext_resource type=\"Texture2D\" path=\"../textures/palette_{theme}_mr.png\" id=\"3\"]\n\n\
[resource]\n\
shader = ExtResource(\"1\")\n\
shader_parameter/albedo_tex = ExtResource(\"2\")\n\
shader_parameter/mr_tex = ExtResource(\"3\")\n\
shader_parameter/style_mode = {mode}\n\
shader_parameter/edge_lift = {edge_lift}\n\
shader_parameter/cavity_strength = {cavity}\n\
shader_parameter/ground_ao = {ground_ao}\n\
shader_parameter/wear_strength = {wear}\n\
shader_parameter/cel_steps = 3.0\n"
    )
}

fn godot_glass_tres() -> &'static str {
    "[gd_resource type=\"StandardMaterial3D\" format=3]\n\n\
[resource]\n\
transparency = 1\n\
albedo_color = Color(0.75, 0.82, 0.82, 0.32)\n\
metallic = 0.05\n\
roughness = 0.08\n"
}

fn load_manifest(path: &str) -> Result<PackManifest, Vec<String>> {
    let text = std::fs::read_to_string(path).map_err(|e| vec![format!("cannot read {path}: {e}")])?;
    yaml_serde::from_str::<PackManifest>(&text).map_err(|e| vec![format!("invalid pack manifest {path}: {e}")])
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), Vec<String>> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| vec![format!("cannot create {}: {e}", parent.display())])?;
    }
    std::fs::write(path, bytes).map_err(|e| vec![format!("cannot write {}: {e}", path.display())])
}

fn build_one(a: &Expanded) -> Result<shape::Made, Vec<String>> {
    shape::materials::condition(&a.condition)?;
    let spec_str = serde_json::to_string(&a.spec).map_err(|e| vec![e.to_string()])?;
    let m = build(&a.gen, &spec_str, None)?;
    if let Some(nm) = m.report["not_merged"].as_array().filter(|x| !x.is_empty()) {
        return Err(vec![format!("{}: unmerged parts {nm:?}", a.id)]);
    }
    Ok(m)
}

pub fn run(args: &[String]) {
    let fail = |code: i32, e: Vec<String>| -> ! {
        println!("{}", serde_json::to_string_pretty(&json!({"ok": false, "errors": e})).unwrap());
        std::process::exit(code);
    };
    let Some(sub) = args.first().map(String::as_str) else {
        fail(2, vec!["use: gen3d pack check|build <manifest.yaml> [--out dir] [--art-style realistic|styled|cartoony] [--quality draft|game|hero] [--atlas|--no-atlas] [--godot] [--collision] [--lods] [--theme name] [--only prefix]".into()]);
    };
    let Some(manifest_path) = args.get(1) else {
        fail(2, vec![format!("gen3d pack {sub} requires <manifest.yaml>")]);
    };

    let (mut out_dir, mut art_cli, mut qual_str, mut atlas_cli, mut f_godot, mut f_collision, mut f_lods, mut theme_cli, mut only_cli) =
        (None::<PathBuf>, None::<ArtStyle>, "game".to_string(), None::<bool>, false, false, false, None::<String>, None::<String>);

    let mut i = 2;
    while i < args.len() {
        let next = |i: &mut usize, flag: &str| -> String {
            *i += 1;
            args.get(*i).cloned().unwrap_or_else(|| fail(2, vec![format!("{flag} needs a value")]))
        };
        match args[i].as_str() {
            "--out" => out_dir = Some(PathBuf::from(next(&mut i, "--out"))),
            "--art-style" => {
                let s = next(&mut i, "--art-style");
                art_cli = Some(ArtStyle::parse(&s).unwrap_or_else(|e| fail(2, vec![e])));
            }
            "--quality" => qual_str = next(&mut i, "--quality"),
            "--atlas" => atlas_cli = Some(true),
            "--no-atlas" => atlas_cli = Some(false),
            "--godot" => f_godot = true,
            "--collision" => f_collision = true,
            "--lods" => f_lods = true,
            "--theme" => theme_cli = Some(next(&mut i, "--theme")),
            "--only" => only_cli = Some(next(&mut i, "--only")),
            other => fail(2, vec![format!("unknown pack flag: {other}")]),
        }
        i += 1;
    }

    let manifest = load_manifest(manifest_path).unwrap_or_else(|e| fail(1, e));
    let art = art_cli.unwrap_or(ArtStyle::Styled);
    let use_atlas = atlas_cli.unwrap_or_else(|| art.default_atlas());
    let tol = level(&qual_str);
    shape::style::set(art);
    quality::set(tol);

    let expanded = expand(&manifest, only_cli.as_deref());
    if expanded.is_empty() {
        fail(1, vec!["manifest expanded to 0 assets".into()]);
    }

    let mut built: Vec<(&Expanded, shape::Made)> = Vec::with_capacity(expanded.len());
    let mut errors: Vec<String> = vec![];
    for a in &expanded {
        match build_one(a) {
            Ok(m) => built.push((a, m)),
            Err(es) => errors.extend(es.into_iter().map(|e| format!("{}: {e}", a.id))),
        }
    }
    if !errors.is_empty() {
        fail(1, errors);
    }

    let total_tris: usize = built.iter().map(|(_, m)| m.parts.iter().map(|p| p.t.len()).sum::<usize>()).sum();

    if sub == "check" {
        let out = json!({
            "ok": true,
            "pack": manifest.name,
            "version": manifest.version,
            "art_style": art.as_str(),
            "quality": qual_str,
            "assets": built.len(),
            "total_triangles": total_tris,
            "ids": built.iter().map(|(a, _)| &a.id).collect::<Vec<_>>()
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
        return;
    }
    if sub != "build" {
        fail(2, vec![format!("unknown pack subcommand {sub}: use check or build")]);
    }
    let out_root = out_dir.unwrap_or_else(|| fail(2, vec!["gen3d pack build requires --out <dir>".into()]));

    // Ensure at least one theme exists (active default theme if manifest omitted themes)
    let mut themes: BTreeMap<String, ThemeYaml> = manifest.themes.clone();
    if themes.is_empty() {
        themes.insert(manifest.default_theme.clone(), ThemeYaml::default());
    }
    let active_theme = theme_cli.unwrap_or_else(|| {
        if themes.contains_key(&manifest.default_theme) { manifest.default_theme.clone() }
        else { themes.keys().next().unwrap().clone() }
    });
    if !themes.contains_key(&active_theme) {
        fail(2, vec![format!("theme {active_theme} not found in manifest themes: {:?}", themes.keys().collect::<Vec<_>>())]);
    }

    // Collect every opaque Material across the entire pack for one shared UV atlas layout
    let all_mats: Vec<Material> = built.iter().flat_map(|(_, m)| m.parts.iter().map(|p| p.material)).collect();
    let atlas_mat_name = format!("M_Pack_{}_{}", manifest.name, art.as_str());
    let mut shared_atlases: BTreeMap<String, Arc<atlas::PaletteAtlas>> = BTreeMap::new();
    let mut texture_files: Vec<String> = vec![];

    if use_atlas {
        for (tname, tspec) in &themes {
            if let Some(pa) = atlas::build_palette_atlas_from_materials(&all_mats, art, manifest.atlas_size.max(64), Some(&tspec.to_spec())) {
                let ap = out_root.join(format!("textures/palette_{tname}_albedo.png"));
                let mp = out_root.join(format!("textures/palette_{tname}_mr.png"));
                write_file(&ap, &pa.albedo_png).unwrap_or_else(|e| fail(1, e));
                write_file(&mp, &pa.mr_png).unwrap_or_else(|e| fail(1, e));
                texture_files.push(format!("textures/palette_{tname}_albedo.png"));
                texture_files.push(format!("textures/palette_{tname}_mr.png"));
                shared_atlases.insert(tname.clone(), Arc::new(pa));
            }
        }
    }

    let active_atlas = shared_atlases.get(&active_theme).cloned();
    let ext_uris = active_atlas.as_ref().map(|_| (
        format!("../textures/palette_{active_theme}_albedo.png"),
        format!("../textures/palette_{active_theme}_mr.png"),
    ));

    // Write Godot 4 shader + ShaderMaterial resources per theme + glass material
    let mut material_files: Vec<String> = vec![];
    if f_godot && use_atlas && active_atlas.is_some() {
        write_file(&out_root.join("shaders/gen3d_pack.gdshader"), godot_shader_source().as_bytes()).unwrap_or_else(|e| fail(1, e));
        for tname in themes.keys() {
            let rel = format!("materials/{}_{}_{}.tres", manifest.name, art.as_str(), tname);
            write_file(&out_root.join(&rel), godot_material_tres(art, tname).as_bytes()).unwrap_or_else(|e| fail(1, e));
            material_files.push(rel);
        }
        let glass_rel = format!("materials/{}_glass.tres", manifest.name);
        write_file(&out_root.join(&glass_rel), godot_glass_tres().as_bytes()).unwrap_or_else(|e| fail(1, e));
        material_files.push(glass_rel);
    }

    // Export every asset GLB (plus optional LODs) sharing the single pack atlas
    let mut catalog_assets: Vec<Value> = Vec::with_capacity(built.len());
    for (a, m) in &built {
        let recipe = json!({
            "generator": a.gen,
            "spec": a.spec,
            "tolerance_mm": tol,
            "condition": a.condition,
            "art_style": art.as_str(),
            "atlas": use_atlas,
            "godot": f_godot,
            "collision": f_collision,
            "pack": manifest.name,
            "theme": active_theme,
        });
        let opts = shape::ExportOpts {
            recipe: recipe.clone(),
            art_style: art,
            atlas: use_atlas,
            atlas_exact: false,
            godot: f_godot,
            collision: f_collision,
            motions: m.motions.clone(),
            shared_atlas: active_atlas.clone(),
            atlas_mat_name: if use_atlas { Some(atlas_mat_name.clone()) } else { None },
            external_atlas_uris: ext_uris.clone(),
            sites: m.sites.clone(),
            affinity_traces: m.traces.clone(),
        };
        let model_rel = format!("models/{}.glb", a.id);
        let bytes = shape::glb_export(&m.parts, &m.ports, &scene::joins(&m.report), &opts);
        write_file(&out_root.join(&model_rel), &bytes).unwrap_or_else(|e| fail(1, e));
        let col_rel = format!("models/{}.json", a.id);
        let sc = shape::collision::sidecar_json(&m.parts);
        write_file(&out_root.join(&col_rel), (serde_json::to_string_pretty(&sc).unwrap() + "\n").as_bytes()).unwrap_or_else(|e| fail(1, e));

        let mut lod_map = serde_json::Map::new();
        if f_lods {
            for (lq, ltol) in quality::LEVELS {
                quality::set(Some(ltol));
                let lm = build_one(a).unwrap_or_else(|e| fail(1, e));
                let mut lopts = opts.clone();
                lopts.motions = lm.motions.clone();
                lopts.recipe["tolerance_mm"] = json!(ltol);
                let lrel = format!("models/{}_{}.glb", a.id, lq);
                let lb = shape::glb_export(&lm.parts, &lm.ports, &scene::joins(&lm.report), &lopts);
                write_file(&out_root.join(&lrel), &lb).unwrap_or_else(|e| fail(1, e));
                let lcol_rel = format!("models/{}_{}.json", a.id, lq);
                let lsc = shape::collision::sidecar_json(&lm.parts);
                write_file(&out_root.join(&lcol_rel), (serde_json::to_string_pretty(&lsc).unwrap() + "\n").as_bytes()).unwrap_or_else(|e| fail(1, e));
                lod_map.insert(lq.to_string(), json!({"file": lrel, "triangles": lm.parts.iter().map(|p| p.t.len()).sum::<usize>()}));
            }
            quality::set(tol);
        }

        let (lo, hi) = shape::bounds(&m.parts);
        let r2 = |x: f64| (x * 100.0).round() / 100.0;
        let tris: usize = m.parts.iter().map(|p| p.t.len()).sum();
        catalog_assets.push(json!({
            "id": a.id,
            "category": a.category,
            "gen": a.gen,
            "model": model_rel,
            "lods": lod_map,
            "triangles": tris,
            "bounds_mm": [lo.map(r2), hi.map(r2)],
            "ports": m.ports,
            "sites": m.report.get("sites").cloned().unwrap_or_else(|| json!({})),
            "motions": m.motions.iter().enumerate().map(|(mi, mot)| json!({
                "node": format!("MOTION_{mi}_{}", if mot.turn { "turn" } else { "slide" }),
                "kind": if mot.turn { "turn" } else { "slide" },
                "pivot_mm": mot.o,
                "axis": mot.axis,
                "from": mot.from,
                "to": mot.to,
                "parts": mot.parts,
            })).collect::<Vec<_>>(),
        }));
    }

    let atlas_entries = active_atlas.as_ref().map(|pa| {
        pa.entries.iter().map(|(n, m, r)| json!({
            "name": n,
            "made_of": m.of,
            "rect": [r.u0, r.v0, r.u1, r.v1]
        })).collect::<Vec<_>>()
    }).unwrap_or_default();

    let catalog = json!({
        "pack": manifest.name,
        "version": manifest.version,
        "grid_mm": manifest.grid_mm,
        "art_style": art.as_str(),
        "quality": qual_str,
        "godot": f_godot,
        "collision": f_collision,
        "active_theme": active_theme,
        "atlas_material": if use_atlas { json!(atlas_mat_name) } else { Value::Null },
        "atlas_size": active_atlas.as_ref().map(|pa| pa.size),
        "themes": themes.keys().collect::<Vec<_>>(),
        "textures": texture_files,
        "shader": if f_godot && use_atlas && active_atlas.is_some() { json!("shaders/gen3d_pack.gdshader") } else { Value::Null },
        "materials": material_files,
        "atlas_entries": atlas_entries,
        "asset_count": catalog_assets.len(),
        "total_triangles": total_tris,
        "assets": catalog_assets,
    });
    write_file(&out_root.join("catalog.json"), serde_json::to_string_pretty(&catalog).unwrap().as_bytes()).unwrap_or_else(|e| fail(1, e));

    let summary = json!({
        "ok": true,
        "pack": manifest.name,
        "out": out_root.to_string_lossy(),
        "art_style": art.as_str(),
        "active_theme": active_theme,
        "themes": themes.keys().collect::<Vec<_>>(),
        "assets": catalog_assets.len(),
        "total_triangles": total_tris,
        "atlas_material": if use_atlas { json!(atlas_mat_name) } else { Value::Null },
        "textures": texture_files.len(),
        "materials": material_files.len(),
        "catalog": out_root.join("catalog.json").to_string_lossy(),
    });
    println!("{}", serde_json::to_string_pretty(&summary).unwrap());
}
