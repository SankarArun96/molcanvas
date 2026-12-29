# MolCanvas license audit: Phase 0 (2026-12-29)

Engineering inventory, not legal advice. COUNSEL marks items needing IP review.
Source: schrodinger/pymol-open-source @ 410f884c40ea96ea9d99fa7779d2a888c3f14596.
Method: LICENSE files and keyword searches, not a file-by-file review.

## PyMOL core
Permissive PyMOL license. Keep copyright and permission notices; no Schrodinger name in advertising.
Slogan: "Based on PyMOL(TM) technology." plus "PyMOL is a trademark of Schrodinger, LLC."

## contrib/ and in-tree third-party code
| Component | License found | Action |
|---|---|---|
| uiuc molfile_plugin | UIUC open source, per-file exceptions possible | Off at first (--vmd-plugins=no); review headers before enabling |
| psfgen, vmdtkcon, intersurf, CHARMM excerpts | Listed as exceptions | Not present in this checkout |
| champ | PyMOL license | Built as chempy.champ._champ |
| mmtf-c | Apache-2.0 | Off at first (--use-msgpackc=no) |
| pocketfft | BSD-3-Clause | Include notice |
| vr (OpenVR) | MIT | Off |
| layer1/FontGLUT* | Kilgard GLUT excerpt, "freely distributable without licensing fees", not public domain | COUNSEL |
| layer1/FontTTF*.h | Bitstream Vera, Arev, SIL-notice fonts | Ship font licenses; COUNSEL to confirm each font |
| marching cubes (ilastik) | BSD-3-Clause | Include notice |
| include/tnt (TNT/JAMA) | Not yet reviewed | OPEN |
| modules/web jquery.js | MIT/GPL dual | Exclude modules/web |
| modules/pmg_qt, pmg_tk | Qt/Tk GUI code | Exclude from bundle |

pyproject.toml lists PySide6 in the optional "dev" extra: never install .[dev].

## Python (PyPI metadata, latest versions, nothing pinned or installed)
| Package | Version | License | Note |
|---|---|---|---|
| prolif | 2.2.3 | Apache-2.0 | Requires mdanalysis (>=2.2.0, or >=2.7.0 on Py>=3.13); constrain to >=2.8.0 |
| mdanalysis | 2.11.0 | LGPLv3+ | Needs your confirmation; its dependencies need auditing |
| prolif-lite | 2.1.4 | Apache | THIRD-PARTY FORK (github.com/rkakamilan/ProLIF), not the ProLIF project |
| rdkit | 2026.9.3 | BSD-3-Clause | Pulls numpy, Pillow |
| numpy | 2.6.0 | BSD-3 and others | Needs Python >=3.12 |

Not yet audited: pandas, scipy, networkx, tqdm, multiprocess, dill, psutil, gemmi (I recall MPL-2.0,
unverified), Pillow.

## Rust
epaint_default_fonts 0.38.1 is "(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0", outside the
allowed list. Approve a font exception or replace the default fonts. Run cargo-deny once a lockfile exists.

## Native libs (audit at build time)
FreeType (FTL/GPLv2 dual: elect FTL), libpng, zlib, GLEW, CPython, MSVC redistributable.
libxml2 is avoided with --libxml=no.

## Phase 1 update
- Linux core links libpng, freetype, libGL, GLEW; no Qt, GLUT, netcdf or libxml2 seen in ldd output.
- GLM is a required build header (MIT).
- The upstream wheel still ships pmg_qt, pmg_tk and web (GUI Python code and JS). Strip in Phase 6 and test.
- Rust tree: see logs/rust-licenses.txt (from cargo metadata; cargo-deny not run).
  unicode-ident carries Unicode-3.0, which is not on your list. deny.toml allows it: please confirm.

## Phase 2 update
- egui default fonts are not compiled in; the app loads a system font at run time (nothing bundled).
- self_cell (Apache-2.0 OR GPL-2.0-only): use under Apache-2.0.
  r-efi (MIT OR Apache-2.0 OR LGPL-2.1-or-later): use under MIT.
- Unicode-3.0 now appears in several crates; still awaiting approval.
