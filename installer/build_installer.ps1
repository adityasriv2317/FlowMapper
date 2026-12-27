$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$releaseDir = Join-Path $root 'target\release'
$distDir = Join-Path $root 'dist'
$stagingDir = Join-Path $distDir 'staging'

if (-not (Test-Path (Join-Path $releaseDir 'flow_mapper.exe'))) {
    throw "Release binary not found at $releaseDir\flow_mapper.exe. Build with: cargo build --release --features self-contained"
}

if (Test-Path $stagingDir) {
    Remove-Item -Recurse -Force $stagingDir
}
New-Item -ItemType Directory -Force -Path $stagingDir | Out-Null

# Copy main exe and icon
Copy-Item (Join-Path $releaseDir 'flow_mapper.exe') $stagingDir
Copy-Item (Join-Path $root 'assets\app.ico') $stagingDir

# Copy self-contained Windows App Runtime files (skip Cargo artifacts & build dirs)
$skipDirs = @('build', 'deps', 'examples', 'incremental')
Get-ChildItem -Path $releaseDir | ForEach-Object {
    if ($_.PSIsContainer) {
        if ($skipDirs -notcontains $_.Name) {
            Copy-Item -Recurse -Path $_.FullName -Destination (Join-Path $stagingDir $_.Name)
        }
    } elseif ($_.Extension -in @('.dll', '.pri', '.mui', '.manifest', '.winmd', '.xbf', '.bin', '.dat')) {
        Copy-Item -Path $_.FullName -Destination $stagingDir
    }
}

$stagedBytes = (Get-ChildItem -Recurse -File $stagingDir | Measure-Object -Property Length -Sum).Sum
$stagedMB = [Math]::Round($stagedBytes / 1MB, 1)
Write-Host "Staged self-contained payload: $stagedMB MB in $stagingDir"

# Locate Inno Setup compiler
$isccCandidates = @(
    'C:\Program Files (x86)\Inno Setup 6\ISCC.exe',
    'C:\Program Files\Inno Setup 6\ISCC.exe',
    (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
)
$iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) { $iscc = $cmd.Source }
}
if (-not $iscc) {
    throw "Inno Setup 6 (ISCC.exe) not found."
}

Write-Host "Building installer with: $iscc"
& $iscc (Join-Path $PSScriptRoot 'FlowMapper.iss')
if ($LASTEXITCODE -ne 0) {
    throw "ISCC failed with exit code $LASTEXITCODE"
}

$cargoToml = Get-Content (Join-Path $root 'Cargo.toml') -Raw
$versionMatch = [regex]::Match($cargoToml, '(?m)^version\s*=\s*"([^"]+)"')
$appVersion = if ($versionMatch.Success) { $versionMatch.Groups[1].Value } else { '0.4.0' }
$installer = Join-Path $distDir "FlowMapper-Setup-$appVersion.exe"
$sizeMB = [Math]::Round((Get-Item $installer).Length / 1MB, 2)
Write-Host "Installer ready: $installer ($sizeMB MB)"
