<#
.SYNOPSIS
    Installs pin-navigator for the current user.

.DESCRIPTION
    Copies pin-navigator-bin.exe and the shell wrappers to %USERPROFILE%\bin,
    adds that folder to the user PATH, and wires the 'pin-navigator' command
    into PowerShell 7, Windows PowerShell 5.1 and Git Bash.

    No administrator rights are needed and nothing outside the user profile is
    touched. Running the script again is safe; the profile lines are rewritten
    in place between marker comments.

.PARAMETER DryRun
    Print what would happen without changing anything.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File .\install.ps1

.EXAMPLE
    .\install.ps1 -DryRun

.NOTES
    This file is intentionally ASCII-only and avoids PowerShell 6+ syntax so
    that Windows PowerShell 5.1 can run it.
#>
[CmdletBinding()]
param(
    [switch] $DryRun
)

$ErrorActionPreference = 'Stop'

$BeginMarker = '# >>> pin-navigator >>>'
$EndMarker   = '# <<< pin-navigator <<<'
$Dest        = Join-Path $env:USERPROFILE 'bin'
$ExeName     = 'pin-navigator-bin.exe'
$WrapperNames = @('pin-navigator.ps1', 'pin-navigator.bat', 'pin-navigator.bash')

function Write-Planned {
    param([string] $Message)
    Write-Host "  $Message"
}

function Invoke-Planned {
    param(
        [string] $Message,
        [scriptblock] $Action
    )
    if ($DryRun) {
        Write-Host "  [dry-run] $Message" -ForegroundColor DarkGray
    } else {
        Write-Host "  $Message"
        & $Action
    }
}

# ---------------------------------------------------------------------------
# Text helpers. Profiles are read and written back with the encoding they
# already use, so a UTF-8, UTF-16 or ANSI profile is never mangled.
# ---------------------------------------------------------------------------

function Get-TextInfo {
    param([string] $Path)

    $result = @{
        Text     = ''
        Encoding = New-Object System.Text.UTF8Encoding($false)
    }

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $result
    }

    $bytes = [System.IO.File]::ReadAllBytes($Path)

    if ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) {
        $result.Encoding = New-Object System.Text.UTF8Encoding($true)
        $result.Text = [System.Text.Encoding]::UTF8.GetString($bytes, 3, $bytes.Length - 3)
        return $result
    }
    if ($bytes.Length -ge 2 -and $bytes[0] -eq 0xFF -and $bytes[1] -eq 0xFE) {
        $result.Encoding = [System.Text.Encoding]::Unicode
        $result.Text = [System.Text.Encoding]::Unicode.GetString($bytes, 2, $bytes.Length - 2)
        return $result
    }
    if ($bytes.Length -ge 2 -and $bytes[0] -eq 0xFE -and $bytes[1] -eq 0xFF) {
        $result.Encoding = [System.Text.Encoding]::BigEndianUnicode
        $result.Text = [System.Text.Encoding]::BigEndianUnicode.GetString($bytes, 2, $bytes.Length - 2)
        return $result
    }

    try {
        $strict = New-Object System.Text.UTF8Encoding($false, $true)
        [void] $strict.GetString($bytes)
        $result.Encoding = New-Object System.Text.UTF8Encoding($false)
    } catch {
        $ansi = [System.Globalization.CultureInfo]::CurrentCulture.TextInfo.ANSICodePage
        $result.Encoding = [System.Text.Encoding]::GetEncoding($ansi)
    }
    $result.Text = $result.Encoding.GetString($bytes)
    return $result
}

function Set-MarkerBlock {
    param(
        [string] $Path,
        [string] $Block,
        [string] $NewLine
    )

    $info = Get-TextInfo -Path $Path
    $text = $info.Text

    $pattern = '(?s)' + [regex]::Escape($BeginMarker) + '.*?' + [regex]::Escape($EndMarker) + '\r?\n?'
    $text = [regex]::Replace($text, $pattern, '')
    $text = $text.TrimEnd([char[]] @("`r", "`n"))
    if ($text.Length -gt 0) {
        $text = $text + $NewLine + $NewLine
    }
    $text = $text + $Block + $NewLine

    if ($DryRun) {
        Write-Host "  [dry-run] update $Path" -ForegroundColor DarkGray
        return
    }

    $parent = Split-Path -Parent $Path
    if (-not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }
    [System.IO.File]::WriteAllText($Path, $text, $info.Encoding)
    Write-Host "  updated $Path"
}

# ---------------------------------------------------------------------------
# PATH helpers (user scope only).
# ---------------------------------------------------------------------------

function Get-UserPath {
    $value = [Environment]::GetEnvironmentVariable('Path', 'User')
    if ($null -eq $value) {
        return ''
    }
    return $value
}

function Test-PathEntry {
    param([string] $PathList, [string] $Entry)
    $wanted = $Entry.TrimEnd('\')
    foreach ($item in ($PathList -split ';')) {
        if ($item -ne '' -and $item.TrimEnd('\').Equals($wanted, [StringComparison]::OrdinalIgnoreCase)) {
            return $true
        }
    }
    return $false
}

# The bash.exe in System32 is the WSL launcher, not Git Bash, and it does not
# read the Windows ~/.bashrc. Only treat a real Git Bash as "bash is present".
function Test-GitBash {
    $command = Get-Command bash -ErrorAction SilentlyContinue
    if ($command -and $command.Source -and $command.Source -notmatch '(?i)\\system32\\bash\.exe$') {
        return $true
    }

    $candidates = @()
    if ($env:ProgramFiles) {
        $candidates += Join-Path (Join-Path $env:ProgramFiles 'Git\bin') 'bash.exe'
    }
    if (${env:ProgramFiles(x86)}) {
        $candidates += Join-Path (Join-Path ${env:ProgramFiles(x86)} 'Git\bin') 'bash.exe'
    }
    if ($env:LOCALAPPDATA) {
        $candidates += Join-Path (Join-Path (Join-Path $env:LOCALAPPDATA 'Programs') 'Git\bin') 'bash.exe'
    }
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return $true
        }
    }
    return $false
}

# ---------------------------------------------------------------------------
# Locate the files to install.
# ---------------------------------------------------------------------------

function Resolve-Asset {
    param([string] $Name)
    $candidates = @(
        (Join-Path $PSScriptRoot $Name),
        (Join-Path (Join-Path $PSScriptRoot 'shell') $Name)
    )
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return $candidate
        }
    }
    return $null
}

$exe = $null
foreach ($candidate in @(
        (Join-Path (Join-Path (Join-Path $PSScriptRoot 'target') 'release') $ExeName),
        (Join-Path $PSScriptRoot $ExeName)
    )) {
    if (Test-Path -LiteralPath $candidate -PathType Leaf) {
        $exe = $candidate
        break
    }
}

if (-not $exe) {
    Write-Error "Could not find $ExeName. Build it first with 'cargo build --release', or extract the release zip and run this script from there."
    exit 1
}

$files = @($exe)
foreach ($name in $WrapperNames) {
    $path = Resolve-Asset -Name $name
    if (-not $path) {
        Write-Error "Could not find $name next to this script."
        exit 1
    }
    $files += $path
}

# ---------------------------------------------------------------------------
# Install.
# ---------------------------------------------------------------------------

Write-Host 'pin-navigator installer'
Write-Host "  binary:      $exe"
Write-Host "  install dir: $Dest"
if ($DryRun) {
    Write-Host '  dry run:     no changes will be made'
}

Invoke-Planned "Create $Dest" {
    New-Item -ItemType Directory -Force -Path $Dest | Out-Null
}

foreach ($file in $files) {
    $target = Join-Path $Dest (Split-Path -Leaf $file)
    Invoke-Planned "Copy $(Split-Path -Leaf $file)" {
        Copy-Item -LiteralPath $file -Destination $target -Force
    }
}

$userPath = Get-UserPath
if (-not (Test-PathEntry -PathList $userPath -Entry $Dest)) {
    $newPath = $Dest
    if ($userPath.Trim().Length -gt 0) {
        $newPath = $userPath.TrimEnd(';') + ';' + $Dest
    }
    Invoke-Planned "Add $Dest to the user PATH" {
        [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
    }
} else {
    Write-Planned "$Dest is already on the user PATH"
}

if (-not (Test-PathEntry -PathList $env:PATH -Entry $Dest)) {
    if (-not $DryRun) {
        $env:PATH = $env:PATH.TrimEnd(';') + ';' + $Dest
    }
}

# PowerShell 7 and Windows PowerShell 5.1 both load profile.ps1, which is
# CurrentUserAllHosts, in every host (console, Windows Terminal, VS Code).
$documents = [Environment]::GetFolderPath('MyDocuments')
$profileBlock = $BeginMarker + "`r`n" + '. "$env:USERPROFILE\bin\pin-navigator.ps1"' + "`r`n" + $EndMarker
$profilePaths = @(
    (Join-Path (Join-Path $documents 'PowerShell') 'profile.ps1'),
    (Join-Path (Join-Path $documents 'WindowsPowerShell') 'profile.ps1')
)
foreach ($profilePath in $profilePaths) {
    Set-MarkerBlock -Path $profilePath -Block $profileBlock -NewLine "`r`n"
}

# Git Bash / MSYS2. Only touch .bashrc when a shell exists that would read it.
$bashrc = Join-Path $env:USERPROFILE '.bashrc'
if (Test-GitBash) {
    $bashBlock = $BeginMarker + "`n" + '[ -f "$HOME/bin/pin-navigator.bash" ] && . "$HOME/bin/pin-navigator.bash"' + "`n" + $EndMarker
    Set-MarkerBlock -Path $bashrc -Block $bashBlock -NewLine "`n"
} else {
    Write-Host '  no Git Bash found; skipped ~/.bashrc'
    Write-Host '  in Git Bash, add this to ~/.bashrc yourself:'
    Write-Host '    . "$HOME/bin/pin-navigator.bash"'
}

# ---------------------------------------------------------------------------
# Warn about older copies that could confuse people.
# ---------------------------------------------------------------------------

$installedExe = Join-Path $Dest $ExeName
foreach ($command in @(Get-Command pin-navigator-bin -All -ErrorAction SilentlyContinue)) {
    if ($command.Source -and $command.Source -ne $installedExe) {
        Write-Warning "Another pin-navigator-bin was found at '$($command.Source)'. The wrappers use the copy in $Dest, so the old one is only dead weight. Remove it if you like (for example: cargo uninstall pin-navigator)."
    }
}

Write-Host ''
if ($DryRun) {
    Write-Host 'Dry run finished. Nothing was changed. Re-run without -DryRun to install.'
} else {
    Write-Host 'Done. Close every terminal window (including Windows Terminal), open a new one, then run:'
    Write-Host ''
    Write-Host '  pin-navigator'
    Write-Host ''
    Write-Host 'PowerShell 7 and Windows PowerShell 5.1 load it from profile.ps1,'
    Write-Host 'cmd finds pin-navigator.bat on the PATH, and Git Bash sources ~/.bashrc.'
}
