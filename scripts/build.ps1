param(
    [switch]$SkipInstaller
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$manifest = Join-Path $repoRoot 'src-tauri\Cargo.toml'
$exePath = Join-Path $repoRoot 'src-tauri\target\release\quotatray.exe'
$issPath = Join-Path $repoRoot 'installer\setup.iss'
$distDir = Join-Path $repoRoot 'dist'
$setupExe = Join-Path $distDir 'QuotaTray_Setup.exe'

Push-Location $repoRoot
try {
    $hasTauriCli = $false
    try {
        & cargo tauri --version *> $null
        if ($LASTEXITCODE -eq 0) { $hasTauriCli = $true }
    } catch {
        $hasTauriCli = $false
    }

    # Keep the build machine's user path out of the binary.
    $env:RUSTFLAGS = "$env:RUSTFLAGS --remap-path-prefix=$env:USERPROFILE=~"

    if ($hasTauriCli) {
        Write-Host 'Building QuotaTray with cargo tauri build...'
        & cargo tauri build
    } else {
        Write-Host 'cargo-tauri not found; building with cargo build --release...'
        & cargo build --release --manifest-path $manifest
    }

    if ($LASTEXITCODE -ne 0) {
        throw "Build failed with exit code $LASTEXITCODE"
    }

    if (-not (Test-Path -LiteralPath $exePath)) {
        throw "Release binary not found at $exePath"
    }

    if ($SkipInstaller) {
        Write-Host "Build complete: $exePath"
        return
    }

    $iscc = $null
    $cmd = Get-Command iscc -ErrorAction SilentlyContinue
    if ($cmd) {
        $iscc = $cmd.Source
    } else {
        $candidates = @(
            (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
            'C:\Program Files (x86)\Inno Setup 6\ISCC.exe',
            'C:\Program Files\Inno Setup 6\ISCC.exe'
        )
        foreach ($candidate in $candidates) {
            if ($candidate -and (Test-Path -LiteralPath $candidate)) {
                $iscc = $candidate
                break
            }
        }
    }

    if (-not $iscc) {
        throw 'Inno Setup 6 (ISCC.exe) not found in PATH or standard install locations.'
    }

    New-Item -ItemType Directory -Force -Path $distDir | Out-Null
    Write-Host "Compiling installer with $iscc..."
    & $iscc $issPath
    if ($LASTEXITCODE -ne 0) {
        throw "ISCC failed with exit code $LASTEXITCODE"
    }

    if (-not (Test-Path -LiteralPath $setupExe)) {
        throw "Expected installer not found at $setupExe"
    }

    Write-Host "Installer created: $setupExe"
} finally {
    Pop-Location
}
