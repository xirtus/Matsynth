# Matsynth: materials grown from math

`crates/foreplay-matsynth` (MPL-2.0) grows photoreal PBR materials by simulating how a surface
forms, instead of shipping photo scans: like PMS fakes an instrument by simulating the string
and body, Matsynth fakes a Poly Haven scan by simulating the bark, soil or rock. It bakes the
layers a scan ships (albedo, OpenGL normal, roughness, height) with Poly Haven file names, so an
engine swaps a scan for a grown map by path.

Full report with side-by-sides, scores and the method: `docs/reports/matsynth/index.html`.

## Materials

| name | grows | reference scan (CC0) |
|---|---|---|
| `bark` | splits from girth-growth strain, furrows that interlace, fibre strips | `bark_willow` |
| `forest_floor` | soil bed, leaves/straw/twigs deposited with a z-buffer and rotting, grass tufts | `forrest_ground_01` |
| `rock_face` | joint families with T-junctions, blocks, fracture facets (Hurst 0.8), rounding, stains, chips | `rock_face_04` |
| `mud_leaves` | mud bed, rotting leaves, clover rosettes colonising in patches | `brown_mud_leaves_01` |

## Run

```sh
cargo run --release -p foreplay-matsynth -- gen --out out/ [--size 2048] [--seed 7]
cargo run --release -p foreplay-matsynth -- ab --refs DIR --out ab/ [--fit]
FLORA_MATERIALS=matsynth cargo run --release -p foreplay-flora --bin flora_forest -- --capture shots --views floor,glade --msaa 1
```

`ab` needs the scans' `<name>_{diff,nor_gl,rough}_1k.jpg` in DIR (Poly Haven, CC0). It writes
`ab_<material>.png` sheets (rows: lit by the same sun, albedo, normal; left scan, right synth) and
`ab.md` (colour, brightness and slope spectra per octave, tilt, grain). `--fit` refits the tone
curves in `crates/foreplay-matsynth/fits/` (37 numbers per material); shape is never fitted by
painting, only by changing the sim.

## Rules for improving it

1. Name the physical process first, in the module doc.
2. Change the simulation, never paint the output.
3. Measure component colours from the scan (k-means), not by eye.
4. Every change goes through `ab`: the lit row first, then the bands that disagree. Paste the
   new `ab.md` rows in the PR.
5. Keep materials tileable (`tests/grow.rs` checks seams) and deterministic per seed.

## Light memory (horizon maps)

`horizon.rs` stores, for every texel, how high the relief blocks the sky in a ring of
directions (Max 1988). The surface's shadows on itself then cost two reads and a compare for
any sun. `cargo run --release --example horizon_proof -- NAME OUTDIR` checks it against
shadows marched at quarter-texel steps (1024x1024 tile, 65,536 texels, 12 azimuths that fall
between baked ones). Texels wrong at a 10 / 20 / 45 degree sun:

| azimuths = bytes per texel | cobblestone_square (14 mm) | bark_brown_02 (85 mm) |
|---|---|---|
| 4 | 11.1 / 4.2 / 1.5 % | 12.6 / 8.2 / 5.4 % |
| 8 | 5.1 / 1.7 / 0.4 % | 7.3 / 4.1 / 2.2 % |
| 16 | 2.3 / 0.7 / 0.2 % | 4.4 / 2.4 / 1.3 % |
| 32 | 1.0 / 0.3 / 0.1 % | 2.5 / 1.6 / 0.8 % |

It holds the surface only. Things that move over it need their own shadow (`ball_blocks` is
the simplest case), and a changed surface needs `rebake` around the change.

The CPU bake takes 10 to 13 s for 16 azimuths on 4 cores. `horizon_gpu.rs` (feature `gpu`) runs
the same march as a compute shader, for the whole tile or only around a change, and
`HORIZON_SUN_WGSL` is the reader for any shader. `cargo run --release --features gpu --example
horizon_gpu -- NAME SIZE` checks it against the CPU and times it; on a software card at
512x512 no byte differs by more than 1 of 255 on setts or bark.
