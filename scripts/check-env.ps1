# Reports build tools. UNTESTED: no PowerShell in the authoring sandbox.
foreach ($t in 'rustc','cargo','cmake','git','python','cargo-deny','vcpkg') {
    $c = Get-Command $t -ErrorAction SilentlyContinue
    if ($c) { "{0,-12} {1}" -f $t, $c.Source } else { "{0,-12} MISSING" -f $t }
}
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path $vswhere) {
    & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
} else { "MSVC: vswhere not found" }
if (Get-Command python -ErrorAction SilentlyContinue) { python --version }
