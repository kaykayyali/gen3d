//! A new generator starts with a brief that Kay has answered: docs/briefs/README.md has the questions and says why.
use std::path::Path;
use std::process::Command;

/// Made before there were briefs (Kay, 2026-12-22: these are exempt). A new generator is not added here; it gets a brief.
const BEFORE: [&str; 15] = ["run", "plate", "turned", "case", "body", "lamp", "cut", "library", "scene", "bulb_row", "chain_loop", "hinged_panel", "lever", "spoked_wheel", "tube_frame"];
/// The same for the sub-assemblies of `library`.
const BEFORE_LIBRARY: [&str; 13] = ["battery", "board", "controls", "cooler", "core", "display", "gauges", "handle", "hatch", "keyboard", "lens", "rotors", "sockets"];

/// The text under each heading that starts with `mark` ("\n## " or "\n### ").
fn split(text: &str, mark: &str) -> Vec<(String, String)> {
    text.split(mark).skip(1).map(|s| { let (h, b) = s.split_once('\n').unwrap_or((s, "")); (h.trim().trim_matches('`').into(), b.trim().into()) }).collect()
}
fn sections(text: &str) -> Vec<(String, String)> { split(text, "\n## ") }
/// A date as YYYY-MM-DD somewhere in the line.
fn dated(line: &str) -> bool { line.as_bytes().windows(10).any(|w| w.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })) }
/// What is wrong with a brief, against the questions of the README.
fn wrong(brief: &str, asked: &[(String, String)]) -> Vec<String> {
    let got = sections(brief);
    asked.iter().filter_map(|(h, hint)| match got.iter().find(|(g, _)| g == h) {
        None => Some(format!("no \"{h}\"")),
        Some((_, b)) if b.is_empty() || b == hint => Some(format!("\"{h}\" is not answered")),
        Some((_, b)) if h == "Kay's answer" && !(b.starts_with('>') && dated(b)) => Some("Kay's answer is not a quote with its date".into()),
        _ => None,
    }).collect()
}
/// The generators a brief answers for, and what is wrong with the others it names. A generator is answered for when it
/// has its own "### name" under "What it covers" (what it is, and the picture that shows it, in words no other entry
/// has) AND stands in a "For:" line directly under a dated quote of Kay. A name in a list is not enough.
fn covers(brief: &str) -> (Vec<String>, Vec<String>) {
    let got = sections(brief);
    let body = |h: &str| got.iter().find(|(g, _)| g == h).map(|(_, b)| b.as_str()).unwrap_or("");
    let own = split(&format!("\n{}", body("What it covers")), "\n### ");
    let (mut said, mut quote, mut has_date) = (Vec::<String>::new(), false, false);
    for l in body("Kay's answer").lines().map(str::trim).filter(|l| !l.is_empty()) {
        if l.starts_with('>') { has_date = (quote && has_date) || dated(l); quote = true; continue; }
        if let (Some(names), true) = (l.strip_prefix("For:"), quote && has_date) { said.extend(names.split(',').map(|n| n.trim().trim_end_matches('.').trim_matches('`').to_string()).filter(|n| !n.is_empty())); }
        quote = false; has_date = false;
    }
    let mut bad: Vec<String> = said.iter().filter(|n| !own.iter().any(|(o, _)| o == *n)).map(|n| format!("{n} stands in a For: line but has no \"### {n}\" of its own")).collect();
    let mut good = Vec::new();
    for (i, (n, b)) in own.iter().enumerate() {
        let why = if b.is_empty() { "says nothing" }
            else if !b.contains(".png") && !b.contains(".jpg") { "names no picture" }
            else if own.iter().enumerate().any(|(j, (_, o))| j != i && o == b) { "repeats another entry word for word" }
            else if own.iter().take(i).any(|(o, _)| o == n) { "is there twice" }
            else if !said.contains(n) { "stands under no dated quote of Kay (a For: line)" }
            else { good.push(n.clone()); continue };
        bad.push(format!("\"### {n}\" {why}"));
    }
    (good, bad)
}
fn gen3d(args: &[&str]) -> serde_json::Value { serde_json::from_slice(&Command::new(env!("CARGO_BIN_EXE_gen3d")).args(args).output().unwrap().stdout).unwrap() }

#[test]
fn every_new_generator_has_a_brief_that_kay_answered() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/briefs");
    let asked = sections(&std::fs::read_to_string(dir.join("README.md")).unwrap().replace('\r', ""));
    assert_eq!(asked.len(), 9, "the README's questions");
    let mut all: Vec<String> = gen3d(&["list"]).as_array().unwrap().iter().map(|g| g["name"].as_str().unwrap().to_string()).collect();
    all.extend(gen3d(&["params", "library"])["gens"].as_object().unwrap().keys().cloned());
    let mut files: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|f| f.ends_with(".md") && f != "README.md").collect();
    files.sort();
    let (mut bad, mut by) = (Vec::<String>::new(), std::collections::BTreeMap::<String, String>::new());
    for f in &files {
        let text = std::fs::read_to_string(dir.join(f)).unwrap().replace('\r', "");
        let (good, faults) = covers(&text);
        bad.extend(wrong(&text, &asked).into_iter().chain(faults).map(|w| format!("{f}: {w}")));
        for n in good {
            if !all.contains(&n) { bad.push(format!("{f}: \"### {n}\" is no generator")); }
            if let Some(other) = by.insert(n.clone(), f.clone()) { bad.push(format!("{n}: answered for in both {other} and {f}")); }
        }
    }
    bad.extend(all.iter().filter(|n| !BEFORE.contains(&n.as_str()) && !BEFORE_LIBRARY.contains(&n.as_str()) && !by.contains_key(*n)).map(|n| format!("{n}: no brief in docs/briefs/ answers for it")));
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
#[test]
fn a_generator_that_is_only_listed_is_refused() {
    let brief = |covers: &str, kay: &str| format!("x\n## What it covers\n\n{covers}\n\n## Kay's answer\n\n{kay}\n");
    let two = "### pump\n\nThe pump left of the board. sheet.png\n\n### `fan`\n\nThe fan in its ring. sheet_close.png";
    let yes = "> \"Build these\"\n> he said. (2026-12-22, with plant.jpg)\n\nFor: pump, `fan`.";
    assert_eq!(covers(&brief(two, yes)), (vec!["pump".to_string(), "fan".to_string()], vec![]));
    // a third name added to the list, with no entry of its own
    let (good, bad) = covers(&brief(two, "> \"Build these\" (2026-12-22)\n\nFor: pump, fan, rag"));
    assert_eq!((good.len(), bad.len()), (2, 1), "{bad:?}");
    // an entry of its own, but under no quote; under a quote with no date; after other text; For: before the quote
    let three = format!("{two}\n\n### rag\n\nA rag on a hook. rag.png");
    for kay in ["> \"Build these\" (2026-12-22)\n\nFor: pump, fan", "> \"Build these\" (2026-12-22)\n\nFor: pump, fan\n\n> \"and rags\"\n\nFor: rag", "> \"Build these\" (2026-12-22)\n\nFor: pump, fan\n\nHe would want rags too.\n\nFor: rag", "For: rag\n\n> \"Build these\" (2026-12-22)\n\nFor: pump, fan"] {
        let (good, bad) = covers(&brief(&three, kay));
        assert_eq!((good, bad.len()), (vec!["pump".to_string(), "fan".to_string()], 1), "{kay}");
    }
    // a second quote of its own covers it
    assert_eq!(covers(&brief(&three, "> \"Build these\" (2026-12-22)\n\nFor: pump, fan\n\n> \"and the rag\" (2026-12-23)\n\nFor: rag")).0.len(), 3);
    // an entry that says nothing, names no picture, or is a copy of its neighbour
    for covers_ in ["### pump", "### pump\n\nThe pump.", "### pump\n\nA part. sheet.png\n\n### fan\n\nA part. sheet.png"] { assert!(covers(&brief(covers_, yes)).0.is_empty(), "{covers_}"); }
}
