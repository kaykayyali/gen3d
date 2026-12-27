---
purpose: Subject brief for the 4 Phase B2 cargo, mobility and furniture-frame reusable sub-assemblies (D-14, D-15, D-10, D-11)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-26
---

# Brief: Phase B2 cargo, mobility and frame sub-assemblies (`caster_wheel`, `pallet_skid`, `crate_box`, `table_frame`)

Reference sheet shown to Kay: `docs/briefs/phase-b2-cargo-ref.jpg` (2x2 studio sheet: top-left industrial swivel caster wheel, top-right Euro timber & galvanized steel pallets, bottom-left braced wooden shipping crate & olive steel hinged equipment trunk, bottom-right steel-and-timber leg-and-apron structural frame with leveling feet).

## Why build it

Workshop, warehouse, survival, medical, military-range, and interior packs all compose rolling carts, benches, beds, storage stacks, and shipping loads out of the same four assemblies: a swivel caster wheel, a forklift pallet skid, a stackable crate/trunk (reusing Wave 0 `strap_hinge`), and a leg-and-apron frame with caster-ready leg ports.

## What the real thing is for

- `caster_wheel`: mounts under carts, tool chests, hospital beds, and benches via a 4-hole square top plate or threaded stem, pivoting cleanly around Z to steer rolling loads.
- `pallet_skid`: standard Euro `1200 x 800 x 144 mm` forklift skid (timber 9-block / stringer or ribbed galvanized steel) providing a flat stackable `cargo_deck` `Site`.
- `crate_box`: storage/shipping container in `timber_crate`, `steel_trunk`, or `ammo_can` style with optional hinged lid (composing Wave 0 `strap_hinge` into a single `MOTION_0_turn` pivot), pull handles, and front draw-latches.
- `table_frame`: structural leg-and-apron frame for `workbench`, `cart`, or `scaffold` builds with lower stretchers, bolted corner gussets, optional lower shelf, and bottom leg ports accepting `caster_wheel`.

## How it is made and held

- `caster_wheel`: rubber tire + spoked/solid rim on steel hub + hex axle bolt & nut held inside a beveled U-fork yoke (left mirrored to right), attached below a swivel ball-bearing raceway collar and beveled 4-hole square mounting plate (with corner bolts) or threaded stem.
- `pallet_skid`: 3 bottom runner boards/rails, 9 chamfered spacer blocks (or continuous stringers), cross stringer boards, and chamfered top deck planks (or ribbed corrugated steel sheet on steel pallets).
- `crate_box`: hollow walls + floor (when lidded/open) or solid closed box (`lid: "none"`), corner reinforcement brackets/cleats with rivets (`detail_level >= 1`), recessed side U-pull handles, front draw-latch clasp(s), and optional hinged lid composed with Wave 0 `strap_hinge`×2 folded via `m.take_motion_parts()`.
- `table_frame`: 4 vertical tubular/square steel legs with leveling footpads / baseplates / caster sockets, upper timber or steel apron rails bolted through corner gusset plates (`hw::bevel_box` + `hw::bolt_washer`), lower H-stretcher rails, and optional shelf deck.

## What moves, carries and connects

- `caster_wheel`: static swivel angle (`swivel_deg`) about vertical axis; exposes `Port` `mount` (`caster_mount`, `+Z` at top plate) and `Site` `ground` (`-Z` at Z=0).
- `pallet_skid`: static; exposes `Site` `top` (`cargo_deck`), `Site` `base`, and `Port`s `fork_front` / `fork_back`.
- `crate_box`: `MOTION_0_turn` unified lid pivot when `lid` is `open` or `shut` (static when `lid: "none"`); exposes `Site` `top`, `Site` `inside_floor`, `Site` `front`, and `Site` `base`.
- `table_frame`: static; exposes `Site` `top` (`table_top`), optional `Site` `lower_shelf`, and 4 bottom `Port`s `leg_fl`, `leg_fr`, `leg_bl`, `leg_br` (`kind: "caster_mount"`).

## What touches it

Floor grit and tire scuffing on caster wheels, forklift tines inside pallet pockets, corner bumps and strap wear on crates/trunks, greasy hands on latches and pull handles, and boots/scratches on table frame stretchers and corner gussets.

## What varies

- `caster_wheel`: `wheel_d` (60–300), `wheel_w` (24–80), `swivel_deg` (0–360), `brake` (`bool`), `mount` (`plate`/`stem`), `wheel` (`spoked`/`solid`).
- `pallet_skid`: `size` ([600–2400, 600–1600], default `[1200, 800]`), `height` (110–200, default 144), `material` (`timber`/`steel`), `runner` (`block`/`stringer`).
- `crate_box`: `size` ([250–2400, 220–1600, 180–1400], default `[800, 520, 460]`), `style` (`timber_crate`/`steel_trunk`/`ammo_can`), `lid` (`open`/`shut`/`none`), `open_deg` (0–115), `handles`/`latch` (`bool`).
- `table_frame`: `size` ([600–3200, 400–1600, 400–2400], default `[1600, 800, 860]`), `style` (`workbench`/`cart`/`scaffold`), `feet` (`leveling`/`plate`/`socket`), `shelf_h` (`0` none or `120..h-180`).

## How the program does it

- Reuses `strap_hinge` (via `gen()` + `m.take_motion_parts()`), `scripts/_standards.rhai`, and `scripts/_hardware.rhai`.
- `detail_level()` 0/1/2 drives corner fillets, bevels, bolt+washer fasteners, bearing balls/race rings, spoke count, and draw-latch geometry from one canonical script per generator (`D-15`).
- What it cannot do automatically is wood-grain splinters or fabric strap creases (handled by TextureCraft PBR bake maps).
- Checked in `sheet.png` (`BAKED` hero + `ATLAS 512` styled) and strict cross-host scenes in `crates/gen3d/tests/composition.rs` (rolling `table_frame` on 4× `caster_wheel` + `pallet_skid` loaded with stacked `crate_box`).

## What it covers

### caster_wheel
A heavy-duty industrial swivel caster wheel with 4-hole mounting plate or stem, bearing race, U-fork yoke, axle bolt, and spoked/solid rubber wheel (top-left of `phase-b2-cargo-ref.jpg`). Shown in `caster_wheel` `sheet.png`.

### pallet_skid
A standard Euro timber or ribbed galvanized steel forklift pallet skid with fork pockets and stackable `top` deck (top-right of `phase-b2-cargo-ref.jpg`). Shown in `pallet_skid` `sheet.png`.

### crate_box
A braced wooden shipping crate, hinged olive/steel equipment trunk, or ammo can with handles, latches, and optional unified `strap_hinge` lid motion (bottom-left of `phase-b2-cargo-ref.jpg`). Shown in `crate_box` `sheet.png`.

### table_frame
A structural steel-and-timber leg-and-apron frame for workbenches, utility carts, or scaffolds with corner gussets, stretchers, and 4 bottom `caster_mount` leg ports (bottom-right of `phase-b2-cargo-ref.jpg`). Shown in `table_frame` `sheet.png`.

## Kay's answer

> "(Recommended) Build all 8 Phase B sub-assemblies together in one parallel wave (B1 civil + B2 cargo/frames)"
> "(Recommended) Use the reference-sheet defaults: Euro 1200x800 timber/steel pallet_skid; crate_box composing strap_hinge when lidded; table_frame exposing 4 bottom caster_mount ports for caster_wheel" (2026-12-26, with `docs/briefs/phase-b2-cargo-ref.jpg`)

For: caster_wheel, pallet_skid, crate_box, table_frame.
