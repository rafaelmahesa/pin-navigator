<#
.SYNOPSIS
    Removes the pin-navigator installation for the current user.

.DESCRIPTION
    Deletes the copy in %USERPROFILE%\bin, removes it from the user PATH and
    strips the marker block that install.ps1 added to the PowerShell and Git
    Bash profile files. Your saved pins are kept.

.PARAMETER DryRun
    Print what would happen without changing anything.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File .\uninstall.ps1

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
$InstalledFiles = @(
    'pin-navigator-bin.exe',
    'pin-navigator.ps1',
    'pin-navigator.bat',
    'pin-navigator.bash'
)

function Write-Planned {
    param([string] $Message)
    Write-Host "  $Message"
}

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

function Remove-MarkerBlock {
    param([string] $Path)

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return
    }

    $info = Get-TextInfo -Path $Path
    if ($info.Text.IndexOf($BeginMarker) -lt 0) {
        return
    }

    $pattern = '(?s)' + [regex]::Escape($BeginMarker) + '.*?' + [regex]::Escape($EndMarker) + '\r?\n?'
    $text = [regex]::Replace($info.Text, $pattern, '')
    $text = $text.TrimEnd([char[]] @("`r", "`n"))

    # Keep the file's existing line endings instead of forcing CRLF.
    $newLine = "`n"
    if ($info.Text.Contains("`r`n")) {
        $newLine = "`r`n"
    }
    if ($text.Length -gt 0) {
        $text = $text + $newLine
    }

    if ($DryRun) {
        Write-Host "  [dry-run] clean $Path" -ForegroundColor DarkGray
        return
    }
    [System.IO.File]::WriteAllText($Path, $text, $info.Encoding)
    Write-Host "  cleaned $Path"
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

Write-Host 'pin-navigator uninstaller'
Write-Host "  install dir: $Dest"
if ($DryRun) {
    Write-Host '  dry run:     no changes will be made'
}

foreach ($name in $InstalledFiles) {
    $path = Join-Path $Dest $name
    if (Test-Path -LiteralPath $path) {
        if ($DryRun) {
            Write-Host "  [dry-run] delete $path" -ForegroundColor DarkGray
        } else {
            Remove-Item -LiteralPath $path -Force
            Write-Host "  deleted $path"
        }
    }
}

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if ($null -eq $userPath) {
    $userPath = ''
}
if (Test-PathEntry -PathList $userPath -Entry $Dest) {
    $wanted = $Dest.TrimEnd('\')
    $kept = @()
    foreach ($item in ($userPath -split ';')) {
        if ($item -ne '' -and $item.TrimEnd('\').Equals($wanted, [StringComparison]::OrdinalIgnoreCase)) {
            continue
        }
        $kept += $item
    }
    $newPath = $kept -join ';'
    if ($DryRun) {
        Write-Host "  [dry-run] remove $Dest from the user PATH" -ForegroundColor DarkGray
    } else {
        [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
        Write-Host "  removed $Dest from the user PATH"
    }
} else {
    Write-Planned "$Dest is not on the user PATH"
}

$documents = [Environment]::GetFolderPath('MyDocuments')
$profilePaths = @(
    (Join-Path (Join-Path $documents 'PowerShell') 'profile.ps1'),
    (Join-Path (Join-Path $documents 'WindowsPowerShell') 'profile.ps1'),
    (Join-Path $env:USERPROFILE '.bashrc')
)
foreach ($profilePath in $profilePaths) {
    Remove-MarkerBlock -Path $profilePath
}

# Remove the folder only when it is empty, so nothing else is harmed.
if (-not $DryRun -and (Test-Path -LiteralPath $Dest)) {
    $remaining = @(Get-ChildItem -LiteralPath $Dest -Force -ErrorAction SilentlyContinue)
    if ($remaining.Count -eq 0) {
        Remove-Item -LiteralPath $Dest -Force
        Write-Host "  removed the empty folder $Dest"
    }
}

$pinsPath = Join-Path (Join-Path $env:APPDATA 'pin-navigator') 'pins.json'
Write-Host ''
if ($DryRun) {
    Write-Host 'Dry run finished. Nothing was changed.'
} else {
    Write-Host 'Done. Open a new terminal so the PATH change takes effect.'
}
Write-Host "Your saved pins were left alone: $pinsPath"
