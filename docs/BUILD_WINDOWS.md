# Building MolCanvas on Windows

DRAFT: nothing here has been run on Windows.

## Quick build (start here)
From the repository root, with VS 2022 C++ tools, Rust (msvc), Git, CPython 3.12 x64 and vcpkg:

    pwsh scripts/build-windows.ps1 -VcpkgRoot C:\vcpkg
    .\run-molcanvas.cmd

Or push the repository to GitHub and run the "windows" workflow. It builds and tests only; it
publishes no installer. The sections below are background notes from earlier phases.

## Prerequisites
- VS 2022 Build Tools with "Desktop development with C++"
- Rust (x86_64-pc-windows-msvc); egui 0.38.1 needs rustc 1.95
- CMake >= 3.13.3, Git, PowerShell 7
- CPython 3.12 x64 (proposed)
- vcpkg: glew, freetype, libpng
- cargo-deny

Check with: pwsh scripts/check-env.ps1

## Source
    git clone https://github.com/schrodinger/pymol-open-source native/pymol-core/src
    git -C native/pymol-core/src checkout 410f884c40ea96ea9d99fa7779d2a888c3f14596

## Upstream build
- CMakeLists.txt gets its source and library lists from setup.py, so build through setup.py.
- Output: Python extensions pymol._cmd and chempy.champ._champ.
- Planned options: --glut=no --openvr=no --vmd-plugins=no --libxml=no --use-msgpackc=no
  (exact invocation through the build backend to be confirmed in Phase 1).
- Windows libs: glew32, freetype, libpng, opengl32, Advapi32, Ws2_32, located via PREFIX_PATH.
- CRT: /MD, release libraries only.

## Phase 1 (tested on Linux only)
Extra build dependency: GLM headers (vcpkg: glm).
    pwsh scripts/build-pymol-core.ps1 -PrefixPath <vcpkg>\installed\x64-windows
    pip install --no-deps dist/wheels/<wheel>   # into a venv with numpy
    $env:PYO3_PYTHON = "<venv>\Scripts\python.exe"
    $env:PYTHONPATH = "<venv>\Lib\site-packages"
    cargo test --workspace
The Python and GLEW DLLs must be discoverable at run time.

## Phase 2 prototype (tested on Linux, Mesa software rendering)
    cargo run -p app
Needs rustc 1.95+ (tested 1.97). macOS has no 3.x+ Compatibility profile; a port would need the
OpenGL 2.1 fallback.

## Runtime data
Set PYMOL_DATA to <pymol checkout>\data (without it, `fragment` yields no atoms; seen on Linux).
