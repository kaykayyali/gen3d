---
purpose: The decision of 2026-12-23, handed by Kay to Fable, that a brief is written per thing Kay looked at, with every generator under a dated quote
owner: kaykayyali
issue: "#9"
last-reviewed: 2026-12-23
id: D-9
date: 2026-12-23
status: active
decided-by: https://git.damascusfront.net/kaykayyali/gen3d/issues/9
---

## Decision

Decided by a Fable agent, to whom Kay handed the question. It is not Kay's approval of any brief's content.

1. A brief is one file per subject: the thing Kay looked at and answered about (a plant room, a vault door). Not one
   file per generator (Kay cannot judge a bearing; 42 times seven answers would be signed unread), and not one per
   "family" (a family is the builder's grouping and grows; what joins later was never put to him).
2. Inside it every generator has its own `###` entry under "What it covers" (the real part, why Kay's words reach it,
   the picture that shows it) and stands in a `For:` line directly under the dated quote of Kay that covers it. A
   generator thought of later needs words of his own.
3. `cargo test --test briefs` holds this: it refuses a generator with no entry, an empty or copied entry, one that
   names no picture, a name that is only listed, an entry under no dated quote, a generator in two briefs and an entry
   for no generator. It cannot tell whether Kay said it.
4. For the old machine works: Kay's two sentences cover 31 generators (`docs/briefs/old-works.md`). Eleven built beside
   them (riveted_tank, column_radiator, hydrant, hose_box, tool_board, grease_can, rag, valve_tag, floor_duct_cover,
   niche_frame, lane_frame) are not covered and need one look by Kay.
5. Next subjects: before any code one sheet of three or four real ones, the builder's pick first, and one question.

## Kay's words

> I'm going to defer this to Fable. I don't really understand the question.

(2026-12-23, relayed by the coordinator of the NAGER project. A hand-over of the question, not an approval.)

## Context

The briefs rule (#4) asked for one file a generator. The old machine works came as 42 generators with one brief written
after the build and two sentences of Kay about one painting of a plant room. The question was whether one brief per
family is enough. The full text of the decision, with the README wording and the test, came with the hand-over and is
in this commit (`docs/briefs/README.md`, `crates/gen3d/tests/briefs.rs`).
