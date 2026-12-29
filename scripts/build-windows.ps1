# One-command Windows build of MolCanvas. NOT YET RUN ON WINDOWS.
# Needs: VS 2022 C++ tools, Rust (msvc), Git, CPython 3.12 x64 on PATH, vcpkg.
param([string]$VcpkgRoot = $(if ($env:VCPKG_INSTALLATION_ROOT) { $env:VCPKG_INSTALLATION_ROOT } else { $env:VCPKG_ROOT }))
$ErrorActionPreference = "Stop"
function Check($what) { if ($LASTEXITCODE) { throw "$what failed ($LASTEXITCODE)" } }
if (-not $VcpkgRoot) { throw "Pass -VcpkgRoot or set VCPKG_ROOT" }
$root = Split-Path $PSScriptRoot
Set-Location $root

$src = "$root\native\pymol-core\src"
if (-not (Test-Path "$src\setup.py")) {
    git clone https://github.com/schrodinger/pymol-open-source $src; Check "clone"
    git -C $src checkout 410f884c40ea96ea9d99fa7779d2a888c3f14596; Check "checkout"
}

& "$VcpkgRoot\vcpkg.exe" install glew freetype libpng glm --triplet x64-windows; Check "vcpkg"
$deps = "$VcpkgRoot\installed\x64-windows"
# PyMOL links "libpng.lib"; vcpkg names it libpng16.lib.
if (-not (Test-Path "$deps\lib\libpng.lib")) { Copy-Item "$deps\lib\libpng16.lib" "$deps\lib\libpng.lib" }

python -c "import sys; assert sys.version_info[:2] == (3, 12), sys.version"; Check "Python 3.12 check"
python -m venv .venv; Check "venv"
$py = "$root\.venv\Scripts\python.exe"
& $py -m pip install "numpy>=2,<2.5" setuptools cmake wheel pytest -r python\requirements-static.txt; Check "pip"

$env:PREFIX_PATH = $deps
Remove-Item dist\wheels -Recurse -Force -ErrorAction SilentlyContinue
& $py -m pip wheel $src --no-deps --no-build-isolation -w dist\wheels `
    -C glut=false -C openvr=false -C vmd-plugins=false -C libxml=false -C use-msgpackc=no; Check "PyMOL build"
$wheel = (Get-ChildItem dist\wheels\*.whl | Select-Object -First 1).FullName
& $py -m pip install --no-deps --force-reinstall $wheel; Check "wheel install"

# Python does not search PATH for an extension's DLLs, so put them beside pymol\_cmd.
$site = "$root\.venv\Lib\site-packages"
Copy-Item "$deps\bin\*.dll" "$site\pymol\"

$base = & $py -c "import sys; print(sys.base_prefix)"
$env:PYO3_PYTHON = $py
$env:PYTHONHOME = $base
$env:PYTHONPATH = "$root\python;$site"
$env:PYMOL_DATA = "$src\data"
$env:PATH = "$base;$deps\bin;$env:PATH"

cargo build --release -p app; Check "cargo build"
cargo test --workspace; Check "cargo test"
# Run pytest with the venv's own settings.
Remove-Item Env:PYTHONHOME
& $py -m pytest -q tests; Check "pytest"

@"
@echo off
set PYTHONHOME=$base
set PYTHONPATH=$root\python;$site
set PYMOL_DATA=$src\data
set PATH=$base;$deps\bin;%PATH%
"$root\target\release\molcanvas.exe" %*
"@ | Set-Content -Encoding oem "$root\run-molcanvas.cmd"
Write-Host "Done. Start with run-molcanvas.cmd (developer build: uses paths on this machine)."
