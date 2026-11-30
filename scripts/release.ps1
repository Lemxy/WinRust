# Dispatch the checked, signed VN release workflow. Commit/push the version first.
param([string]$Version, [string]$Notes)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
if ((git remote get-url origin) -notmatch 'github\.com[/:]iamtayky/WinRust-VN(?:\.git)?$') { throw 'origin is not iamtayky/WinRust-VN' }
if ((git branch --show-current) -ne 'main' -or (git status --porcelain)) { throw 'Release from a clean, pushed main checkout' }
$current = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
if ($Version -and $Version -ne "v$current") { throw 'Bump Cargo.toml/Cargo.lock with scripts/bump-version.mjs, then commit and push first' }
$notesFile = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName() + '.md')
try {
    [IO.File]::WriteAllText($notesFile, [string]$Notes, (New-Object Text.UTF8Encoding $false))
    gh workflow run release.yml --repo iamtayky/WinRust-VN --ref main --field "notes=@$notesFile"
    if ($LASTEXITCODE) { throw 'Could not dispatch VN release workflow' }
} finally { Remove-Item -LiteralPath $notesFile -ErrorAction SilentlyContinue }
Write-Host 'Release requested. Follow the Release WinRust-VN workflow on GitHub Actions.'
