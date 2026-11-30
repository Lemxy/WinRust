# Optional helper for the project-local Rust/MSVC installation in .tools/.
# No arguments: build all. Otherwise forward arguments to Cargo, e.g. test --workspace.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$localCargo = Join-Path $root '.tools\cargo'
if (Test-Path -LiteralPath "$localCargo\bin\cargo.exe") {
    $env:CARGO_HOME = $localCargo
    $env:RUSTUP_HOME = Join-Path $root '.tools\rustup'
    $env:PATH = "$localCargo\bin;$env:PATH"
}
$localVs = Join-Path $root '.tools\vs'
if (Test-Path -LiteralPath "$localVs\Common7\Tools\Microsoft.VisualStudio.DevShell.dll") {
    Import-Module "$localVs\Common7\Tools\Microsoft.VisualStudio.DevShell.dll"
    Enter-VsDevShell -VsInstallPath $localVs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64'
}
Set-Location $root
if ($args.Count) { & cargo @args; exit $LASTEXITCODE }
& "$PSScriptRoot\build-all.ps1"
