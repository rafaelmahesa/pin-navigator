<#
.SYNOPSIS
    Builds the release zip for a Windows x86_64 build.

.DESCRIPTION
    Collects the binary, the shell wrappers, the installer and the docs into
    dist\pin-navigator-v<version>-x86_64-pc-windows-msvc\, zips it and writes
    dist\SHA256SUMS.txt.

    Build the binary first, preferably with a static CRT so the result runs
    without the Visual C++ redistributable:

        $env:RUSTFLAGS = '-C target-feature=+crt-static'
        cargo build --release --locked
        ./scripts/package.ps1

.PARAMETER Configuration
    Cargo build profile to package. Defaults to release.
#>
[CmdletBinding()]
param(
    [string] $Configuration = 'release'
)

$ErrorActionPreference = 'Stop'

$Root = Split-Path -Parent $PSScriptRoot
$OutDir = Join-Path $Root 'dist'

$cargoToml = Get-Content -LiteralPath (Join-Path $Root 'Cargo.toml') -Raw
$match = [regex]::Match($cargoToml, '(?m)^version\s*=\s*"([^"]+)"')
if (-not $match.Success) {
    throw 'Could not read the version from Cargo.toml'
}
$Version = $match.Groups[1].Value
$Name = "pin-navigator-v$Version-x86_64-pc-windows-msvc"
$Stage = Join-Path $OutDir $Name

$exe = Join-Path (Join-Path (Join-Path $Root 'target') $Configuration) 'pin-navigator-bin.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
    throw "Missing $exe. Run 'cargo build --release' first."
}

$assets = @(
    $exe,
    (Join-Path (Join-Path $Root 'shell') 'pin-navigator.ps1'),
    (Join-Path (Join-Path $Root 'shell') 'pin-navigator.bat'),
    (Join-Path (Join-Path $Root 'shell') 'pin-navigator.bash'),
    (Join-Path $Root 'install.ps1'),
    (Join-Path $Root 'uninstall.ps1'),
    (Join-Path $Root 'README.md'),
    (Join-Path $Root 'LICENSE-MIT'),
    (Join-Path $Root 'LICENSE-APACHE')
)
foreach ($asset in $assets) {
    if (-not (Test-Path -LiteralPath $asset -PathType Leaf)) {
        throw "Missing release asset: $asset"
    }
}

if (Test-Path -LiteralPath $Stage) {
    Remove-Item -LiteralPath $Stage -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $Stage | Out-Null

foreach ($asset in $assets) {
    Copy-Item -LiteralPath $asset -Destination $Stage -Force
}

# Bash cannot tolerate CRLF, so force LF (and no BOM) in the staged copy.
$stageBash = Join-Path $Stage 'pin-navigator.bash'
$bashText = [System.IO.File]::ReadAllText($stageBash)
$bashText = $bashText.TrimStart([char]0xFEFF)
$bashText = $bashText -replace "`r`n", "`n"
[System.IO.File]::WriteAllText($stageBash, $bashText, (New-Object System.Text.UTF8Encoding($false)))

# cmd wants CRLF in batch files.
$stageBat = Join-Path $Stage 'pin-navigator.bat'
$batText = [System.IO.File]::ReadAllText($stageBat)
$batText = $batText.TrimStart([char]0xFEFF)
$batText = ($batText -replace "`r`n", "`n") -replace "`n", "`r`n"
[System.IO.File]::WriteAllText($stageBat, $batText, (New-Object System.Text.UTF8Encoding($false)))

$zip = Join-Path $OutDir "$Name.zip"
if (Test-Path -LiteralPath $zip) {
    Remove-Item -LiteralPath $zip -Force
}
Compress-Archive -Path $Stage -DestinationPath $zip -CompressionLevel Optimal

$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
$checksumLine = "$hash  $(Split-Path -Leaf $zip)"
$checksums = Join-Path $OutDir 'SHA256SUMS.txt'
Set-Content -LiteralPath $checksums -Value $checksumLine -Encoding ASCII

Write-Host "Packaged $zip"
Write-Host $checksumLine
