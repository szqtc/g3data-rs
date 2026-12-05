# Build a portable Windows folder for g3data-rs.
#
# Windows has no bundle format like macOS's .app or a Linux AppDir: the
# conventional "installer-free" delivery is a folder holding the executable,
# which runs from anywhere (including a USB stick) because the program needs no
# data files next to it — the icon, the manifest and the version resource are
# embedded in the executable itself by build.rs.
#
# The package holds only the application: a single `g3data-rs.exe`. No
# documentation, no licence files — those live in the repository and in the
# release notes.
#
# Usage:
#   .\scripts\make-windows-app.ps1
#       Build release and write:
#         dist\g3data-rs-<version>-windows-<arch>\
#         dist\g3data-rs-<version>-windows-<arch>.zip
#
#   .\scripts\make-windows-app.ps1 -NoBuild
#       Package the executable that is already in the target directory.
#
#   .\scripts\make-windows-app.ps1 -NoZip
#       Leave the folder unpacked (handy when checking it in Explorer).
#
#   .\scripts\make-windows-app.ps1 -Features gpui-fast -Offline
#       Package the alternative GPUI engine build from the local crate cache.
#
# The release build is a GUI-subsystem executable: double-clicking it shows only
# the window, never a console. That also means `--help` writes nothing when it is
# started from a terminal, so the packaging below reports the version from the
# embedded resource rather than by running the program.

[CmdletBinding()]
param(
    [string]$TargetDir = "target-windows",
    [string]$Profile = "release",
    [string[]]$Features = @(),
    [switch]$NoBuild,
    [switch]$NoZip,
    [switch]$Offline
)

function Get-PeSubsystem([string]$Path) {
    # Offset 0x3C holds e_lfanew, the pointer to the PE header; the optional
    # header's Subsystem field sits at +0x5C from there (0x18 signature + 0x44).
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        $reader = New-Object System.IO.BinaryReader($stream)
        $stream.Position = 0x3C
        $peOffset = $reader.ReadInt32()
        $stream.Position = $peOffset + 0x5C
        $subsystem = $reader.ReadUInt16()
    } finally {
        $stream.Dispose()
    }
    switch ($subsystem) {
        2 { 'Windows GUI' }
        3 { 'Windows CUI' }
        default { "unknown ($subsystem)" }
    }
}

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSCommandPath)
Push-Location $root
try {
    $cargoToml = Get-Content 'Cargo.toml' -Raw
    if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
        $version = $Matches[1]
    } else {
        throw 'Cargo.toml has no package version'
    }

    $arch = switch ($env:PROCESSOR_ARCHITECTURE) {
        'AMD64' { 'x86_64' }
        'ARM64' { 'aarch64' }
        'x86' { 'i686' }
        default { $env:PROCESSOR_ARCHITECTURE.ToLowerInvariant() }
    }
    $name = "g3data-rs-$version-windows-$arch"
    $dist = Join-Path $root 'dist'
    $out = Join-Path $dist $name
    $exe = Join-Path (Join-Path $root $TargetDir) (Join-Path $Profile 'g3data-rs.exe')

    if (-not $NoBuild) {
        $env:CARGO_TARGET_DIR = Join-Path $root $TargetDir
        $cargoArgs = @('build')
        if ($Profile -eq 'release') { $cargoArgs += '-r' }
        if ($Features.Count -gt 0) { $cargoArgs += @('--features', ($Features -join ',')) }
        if ($Offline) { $cargoArgs += '--offline' }
        Write-Host "==> cargo $($cargoArgs -join ' ')"
        & cargo @cargoArgs
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    }

    if (-not (Test-Path -LiteralPath $exe)) {
        throw "the executable was not built: $exe"
    }

    if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Recurse -Force }
    New-Item -ItemType Directory -Path $out -Force | Out-Null

    Copy-Item -LiteralPath $exe -Destination (Join-Path $out 'g3data-rs.exe')
    # The package holds nothing but the application: no README / PORTING.md /
    # CHANGELOG.md and no licence files. The licence texts stay in the
    # repository (and are linked from the release notes).

    # The manifest, the icon and the version strings are link-time resources, so
    # packaging is the one place where a missing SDK or resource compiler shows
    # up: report what the executable actually carries.
    $packaged = Join-Path $out 'g3data-rs.exe'
    $info = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($packaged)
    $subsystem = Get-PeSubsystem $packaged
    $bytes = (Get-ChildItem -LiteralPath $out -Recurse -File | Measure-Object -Property Length -Sum).Sum
    Write-Host ("==> {0}" -f $out)
    Write-Host ("    subsystem : {0}" -f $subsystem)
    Write-Host ("    version   : {0}" -f $info.FileVersion)
    Write-Host ("    product   : {0}" -f $info.ProductName)
    Write-Host ("    size      : {0:N1} MB" -f ($bytes / 1MB))

    if ($subsystem -ne 'Windows GUI') {
        Write-Warning 'the executable is not a GUI-subsystem binary; a console window will appear on start-up'
    }
    if ([string]::IsNullOrWhiteSpace($info.FileVersion)) {
        Write-Warning 'the executable carries no version resource (no Windows SDK at build time?)'
    }

    if (-not $NoZip) {
        $zip = Join-Path $dist "$name.zip"
        if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
        Compress-Archive -Path $out -DestinationPath $zip -CompressionLevel Optimal
        Write-Host ("==> {0} ({1:N1} MB)" -f $zip, ((Get-Item -LiteralPath $zip).Length / 1MB))
    }
} finally {
    Pop-Location
}
