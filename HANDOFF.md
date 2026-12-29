# Handoff: Phase 2 done on Linux, NOT verified on Windows or a hardware GPU

## Done
- crates/app: winit 0.30 + glutin 0.32 (Compatibility) + egui_glow 0.38.1; PyMOL drawn into an FBO.
- crates/pymol-sys: start_embedded, draw, reshape, button, drag, idle, needs_redisplay, view.
- Unit tests (3 coordinate tests) and the PyMOL smoke test pass: logs/phase2-test.log.

## Checked by hand under Xvfb (Ubuntu 24.04, rustc 1.97)
- Left rotate, middle pan, right zoom, wheel clipping (camera matrix changed as expected).
- Input outside the viewport ignored; window resize; 1.5x scale factor.
- Surface, transparency (default and transparency_mode 3), antialias 2 render.
- Screenshot: logs/phase2-viewport.png

## Not verified
- Windows; real GPU drivers; moving between monitors with different DPI.
- PyMOL never assigns its default framebuffer (stays 0) and some paths test against it. No fault seen
  on Mesa; test stereo, grid_mode, picking and ambient occlusion, and repeat on Windows.
- Keyboard forwarding is not implemented (only modifier keys with the mouse).
- PyMOL label and line sizes are not scaled for DPI (display_scale_factor).
- No automated GUI test; cargo deny not run.

## Open decisions
MDAnalysis in default bundle; Unicode-3.0. (Font question avoided by using system fonts.)

## Continuation prompt
> Continue MolCanvas. Read HANDOFF.md, docs/ and CLAUDE.md first. Phases 1-2 passed on Linux only.
> Windows results: [paste output, or "not run"]. Do Phase 3 only (egui_dock shell, object tree,
> console and .pml, file dialogs, ray-traced PNG export), report exact commands and output, and
> update HANDOFF.md after each step.

## Phase 3 (2026-12-29): built and partly checked on Linux (Xvfb, Mesa); NOT on Windows
Dock (3D, Objects, Console), viewport toolbar, representation menus, selections, .pml/open/save, ray PNG dialog.
Passed: `cargo test --workspace` (3 coordinate tests, 1 PyMOL smoke test incl. transparent ray PNG).
Seen working: panels, startup feedback in Console, White background button, typed `png ... ray=1`,
export dialog opening, selection state.
Not checked: file dialogs (need zenity or an XDG portal on Linux), Open/RunScript/Save, other toolbar and
object buttons, Up/Down history, mouse rotation inside the dock, DPI changes, `cargo deny`.
Run with PYMOL_DATA=<pymol checkout>/data, otherwise `fragment` yields 0 atoms.
Left out: progress indicator, keyboard input to the 3D view, stderr capture, Interactions/Plugins/Help
menus, sequential frame export (mpng), 2D export. Ray tracing blocks the UI.
Attribution/About text is still required.

## Phase 4 (2026-12-29): built and checked on Linux only
schema.py/schema.rs, ProLIF engine (prolif-lite 2.1.4, no MDAnalysis), CGO renderer, worker thread, menu.
Passed: `pytest tests` (4), `cargo test --workspace` (4 unit + 1 PyMOL smoke). Seen in app (Xvfb):
pi-stack + hydrophobic overlay on a synthetic two-ring complex.
Run needs PYTHONPATH to include <repo>/python, the PyMOL build and site-packages; see requirements-static.txt.
Deviations: PyMOL has no cmd.get_molstr, so cmd.get_str("sdf") is used. Hydrophobic keeps the closest
contact per residue. Water bridges not implemented. MDAnalysis profile not implemented.
Not checked: a real protein-ligand crystal structure; H-bond, salt bridge, halogen, metal, pi-cation
results; Clear overlays button; UI responsiveness during a large analysis; Windows; `cargo deny`.
Caveats: PDB inputs may lack formal charges (salt bridges missed); only state 1 is analysed; a ligand
with no hydrogens is rejected, a partly protonated one is not detected.
Licences to review: tqdm (MPL-2.0 AND MIT), numpy/scipy/Pillow bundled components. Update THIRD-PARTY-NOTICES.

## Phase 5 (2026-12-29): built and checked on Linux only
interactions_plip_xml.py (written from scratch, no PLIP code), 2D tab (diagram.rs, resvg), SVG/PNG save,
click-to-zoom. Passed: `pytest tests` (9), `cargo test --workspace` (5 unit + 1 PyMOL).
Seen in app: 2D diagram of the synthetic complex; residue click moves the 3D camera.
The PLIP parser has only seen SYNTHETIC reports. Test it on a real report.xml before relying on it
(tag names, water bridges, metal complexes, ring/charge groups).
Not built: external `plip` CLI runner. Not checked: PLIP import dialog, Save SVG/PNG dialogs, Windows,
`cargo deny`.
Known bug: 3D residue labels render as solid blocks on the Xvfb run (cause not investigated).
2D layout is simple: hydrogens are drawn and many residues may overlap.

## Windows build attempt (2026-12-29)
Added scripts/build-windows.ps1 and .github/workflows/windows.yml. NEITHER HAS RUN ON WINDOWS.
Checked: `cargo check --workspace --all-targets --target x86_64-pc-windows-msvc` (ok; no linking),
PowerShell parser (0 errors). Likely failure points: vcpkg library names, PyMOL's MSVC compile,
DLL loading, embedded Python paths. The output is a developer build, not a redistributable bundle.

## Phase 6 (2026-12-29)
Plugins (molcanvas_api, plugin_loader.py, docs/PLUGIN_API.md), About dialog, README, licenses/PyMOL-LICENSE.txt,
scripts/gen_notices.py, scripts/bundle-windows.ps1 (NEVER RUN), bundled-Python pinning in main.rs.
Passed: pytest (11), cargo test (5 unit + 1 PyMOL), cargo deny check licenses (with private crates ignored),
Windows-target cargo check, PowerShell parse.
Not checked: Plugins menu and About dialog by hand, gen_notices output completeness, anything on Windows.
Open before release:
- 46+ components ship no license file; add their texts to THIRD-PARTY-NOTICES.
- Font (FontGLUT, FontTTF) and TNT/JAMA items in docs/LICENSE_AUDIT.md need IP counsel.
- deny.toml already allows Unicode-3.0 and Apache-2.0 WITH LLVM-exception, outside CLAUDE.md's list: confirm.
- prolif-lite is a third-party fork (rkakamilan/ProLIF), not the ProLIF project: confirm it is acceptable.
- Choose a license for MolCanvas's own crates.
