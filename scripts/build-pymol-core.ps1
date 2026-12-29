# Builds the PyMOL wheel on Windows. UNTESTED.
param([Parameter(Mandatory)][string]$PrefixPath, [string]$Source = "native/pymol-core/src")
$ErrorActionPreference = "Stop"
$env:PREFIX_PATH = $PrefixPath   # e.g. <vcpkg>\installed\x64-windows
python -m pip install "numpy>=2,<2.5" setuptools cmake wheel
if ($LASTEXITCODE) { throw "pip install failed" }
python -m pip wheel $Source --no-deps --no-build-isolation -w dist/wheels `
    -C glut=false -C openvr=false -C vmd-plugins=false -C libxml=false -C use-msgpackc=no
if ($LASTEXITCODE) { throw "PyMOL build failed" }
