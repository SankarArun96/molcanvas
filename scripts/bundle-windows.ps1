# Assembles dist\MolCanvas after scripts\build-windows.ps1. NOT YET RUN ON WINDOWS.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
Set-Location $root
$py = "$root\.venv\Scripts\python.exe"
$base = & $py -c "import sys; print(sys.base_prefix)"
$out = "$root\dist\MolCanvas"
Remove-Item $out -Recurse -Force -ErrorAction SilentlyContinue
$site = "$out\runtime\Lib\site-packages"
New-Item -ItemType Directory -Force $site | Out-Null

Copy-Item "$root\target\release\molcanvas.exe", "$base\python3*.dll", "$base\vcruntime*.dll" $out
Copy-Item "$base\DLLs" "$out\runtime\DLLs" -Recurse
Get-ChildItem "$base\Lib" -Exclude site-packages, test, tkinter, idlelib | Copy-Item -Destination "$out\runtime\Lib" -Recurse
Get-ChildItem "$root\.venv\Lib\site-packages" -Exclude pip*, setuptools*, wheel*, cmake*, pytest*, _pytest, pluggy*, iniconfig*, pmg_qt, pmg_tk |
    Copy-Item -Destination $site -Recurse
Remove-Item "$site\pymol\wizard\demo.py", "$site\web" -Recurse -Force -ErrorAction SilentlyContinue
Copy-Item "$root\python\molcanvas" "$site\molcanvas" -Recurse
Copy-Item "$root\native\pymol-core\src\data" "$out\pymol_data" -Recurse

& $py scripts\gen_notices.py
if ($LASTEXITCODE) { throw "notice generation failed" }
Copy-Item THIRD-PARTY-NOTICES.txt, README.md $out
Copy-Item licenses "$out\licenses" -Recurse
Copy-Item "$base\LICENSE.txt" "$out\licenses\CPython-LICENSE.txt"
# Native libraries from vcpkg carry their own copyright files.
$share = "$env:VCPKG_ROOT\installed\x64-windows\share"
if ($env:VCPKG_INSTALLATION_ROOT) { $share = "$env:VCPKG_INSTALLATION_ROOT\installed\x64-windows\share" }
Get-ChildItem "$share\*\copyright" | ForEach-Object { Copy-Item $_ "$out\licenses\$($_.Directory.Name).txt" }
Compress-Archive $out "$root\dist\MolCanvas-windows-x64.zip" -Force
