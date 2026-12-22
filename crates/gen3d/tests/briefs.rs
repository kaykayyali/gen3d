//! A new generator starts with a brief that Kay has answered: docs/briefs/README.md has the questions and says why.
use std::path::Path;
use std::process::Command;

/// Made before there were briefs (Kay, 2026-12-22: these are exempt). A new generator is not added here; it gets a brief.
const BEFORE: [&str; 15] = ["run", "plate", "turned", "case", "body", "lamp", "cut", "library", "scene", "bulb_row", "chain_loop", "hinged_panel", "lever", "spoked_wheel", "tube_frame"];
/// The same for the sub-assemblies of `library`.
const BEFORE_LIBRARY: [&str; 13] = ["battery", "board", "controls", "cooler", "core", "display", "gauges", "handle", "hatch", "keyboard", "lens", "rotors", "sockets"];

/// The text under each "## " heading.
fn sections(text: &str) -> Vec<(String, String)> {
    text.split("\n## ").skip(1).map(|s| { let (h, b) = s.split_once('\n').unwrap_or((s, "")); (h.trim().into(), b.trim().into()) }).collect()
}
/// What is wrong with a brief, against the questions of the README.
fn wrong(brief: &str, asked: &[(String, String)]) -> Vec<String> {
    let got = sections(brief);
    asked.iter().filter_map(|(h, hint)| match got.iter().find(|(g, _)| g == h) {
        None => Some(format!("no \"{h}\"")),
        Some((_, b)) if b.is_empty() || b == hint => Some(format!("\"{h}\" is not answered")),
        Some((_, b)) if h == "Kay's answer" && !(b.starts_with('>') && b.as_bytes().windows(10).any(|w| w.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() }))) => Some("Kay's answer is not a quote with its date".into()),
        _ => None,
    }).collect()
}
fn gen3d(args: &[&str]) -> serde_json::Value { serde_json::from_slice(&Command::new(env!("CARGO_BIN_EXE_gen3d")).args(args).output().unwrap().stdout).unwrap() }

#[test]
fn every_new_generator_has_a_brief_that_kay_answered() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/briefs");
    let asked = sections(&std::fs::read_to_string(dir.join("README.md")).unwrap().replace('\r', ""));
    assert_eq!(asked.len(), 8, "the README's questions");
    let mut new: Vec<String> = gen3d(&["list"]).as_array().unwrap().iter().map(|g| g["name"].as_str().unwrap().to_string()).filter(|n| !BEFORE.contains(&n.as_str())).collect();
    new.extend(gen3d(&["params", "library"])["gens"].as_object().unwrap().keys().filter(|n| !BEFORE_LIBRARY.contains(&n.as_str())).cloned());
    let bad: Vec<String> = new.iter().filter_map(|n| match std::fs::read_to_string(dir.join(format!("{n}.md"))) {
        Err(_) => Some(format!("{n}: no docs/briefs/{n}.md")),
        Ok(t) => { let w = wrong(&t.replace('\r', ""), &asked); (!w.is_empty()).then(|| format!("{n}: {}", w.join(", "))) }
    }).collect();
    assert!(bad.is_empty(), "answer the questions of docs/briefs/README.md and put them to Kay before building:\n{}", bad.join("\n"));
}
#[test]
fn a_brief_left_blank_or_without_kay_is_refused() {
    let asked = sections("x\n## Why build it\n\nWhich scenes.\n\n## Kay's answer\n\n> His words. (YYYY-MM-DD)\n");
    let brief = |why: &str, kay: &str| format!("x\n## Why build it\n\n{why}\n\n## Kay's answer\n\n{kay}\n");
    assert!(wrong(&brief("Shelves in every shop.", "> Yes. (2026-12-23)"), &asked).is_empty());
    for (why, kay) in [("", "> Yes. (2026-12-23)"), ("Which scenes.", "> Yes. (2026-12-23)"), ("Shelves.", "> His words. (YYYY-MM-DD)"), ("Shelves.", "He agreed 2026-12-23"), ("Shelves.", "> Yes.")] { assert_eq!(wrong(&brief(why, kay), &asked).len(), 1, "{why} / {kay}"); }
    assert_eq!(wrong("x\n", &asked).len(), 2);
}
