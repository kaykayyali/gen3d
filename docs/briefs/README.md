---
purpose: The questions a new generator answers, with Kay, before its first line of code
owner: kaykayyali
issue: "#4"
last-reviewed: 2026-12-22
---

# Generator briefs

One file a subject, `<subject>.md`: the thing Kay looked at and answered about (a plant room, a vault door, one chair),
written before its generators (or before an old one is reworked to look more real). Not one file a generator: Kay
cannot judge a bearing, he can judge the engine room it is in. Not one file a "family" either: a family grows, and what
joins it later was never put to him.
Kay, 2026-12-22: "what's going to make this generator actually impactful? What makes what this generator makes useful in
the real world? How does it work in the real world?"

1. Look at real ones first: photos, a maker's drawing or catalogue. Link them in the answers.
2. Copy the headings below and answer each with your own pick, in a line or three, with real sizes and counts.
3. Put it to Kay once, through `AskUserQuestion`, with one picture: three or four real ones side by side, your pick
   first, and as questions only what he alone can decide.
4. Quote his answer with its date under "Kay's answer", and under the quote a line `For:` naming the generators his
   words reach: what the picture he saw shows, what he named, and the parts those are split into. Nothing else. A
   generator thought of later needs words of his own; adding it to an old `For:` line says he spoke about it. Then build.
5. After the bake, open the picture each line under "How the program does it" names, and say whether it shows it.

`cargo test --test briefs` fails for a generator that no brief answers for: it needs its own `###` entry under "What it
covers" and a place in a `For:` line under a dated quote. Being listed is not enough. It also fails for an empty
heading, an entry without a picture or copied from its neighbour, and a generator in two briefs. It cannot tell whether
an answer is any good or whether Kay said it; that is what Kay's read is for. Never write his answer for him.

## Why build it

Which scenes need it, seen from how close, and what makes it worth having over the generators there are.

## What the real thing is for

What people use it for, and what makes a good one useful.

## How it is made and held

What it is made of, what fastens it, how many of those, and to what.

## What moves, carries and connects

What turns or slides, where the load goes, what plugs or bolts on. What never moves against its neighbour is one skin.

## What touches it

Hands, feet, weather, other parts: where that wears it, and where not. "Nothing" is an answer.

## What varies

What differs between real ones, with the range, and what never does.

## How the program does it

For each point above: what in the program makes it, what that cannot see or do, and which picture will show it.
(The first wear mask read how sharply a spot curves. That cannot tell the outside of a chair from the inside.)

## What it covers

One `### <generator>` each: the real part it makes, why Kay's words reach it (in his picture, named by him, or a part of which machine), and the picture that shows it (`sheet_close.png`).

## Kay's answer

> His words. (YYYY-MM-DD, with the picture he saw)

For: generator, generator.
