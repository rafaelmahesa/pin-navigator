# Source this file from $PROFILE. install.ps1 copies it to %USERPROFILE%\bin
# and adds the matching dot-source line to your profiles.
#
# The binary cannot change its parent shell's directory, so this wrapper
# collects the chosen path from a temp file and changes to it here.
#
# The binary is resolved next to this file; the PATH is only a fallback, so a
# stale pin-navigator-bin.exe elsewhere cannot shadow the installed one.

$script:PinNavigatorExe = Join-Path $PSScriptRoot 'pin-navigator-bin.exe'
if (-not (Test-Path -LiteralPath $script:PinNavigatorExe -PathType Leaf)) {
    # Nothing next to this file: fall back to the PATH (for example after
    # 'cargo install', or when this file is sourced straight from the repo).
    $script:PinNavigatorExe = 'pin-navigator-bin'
}

function pin-navigator {
    [CmdletBinding()]
    param(
        [Parameter(ValueFromRemainingArguments = $true)]
        [string[]] $Rest
    )

    $exe = $script:PinNavigatorExe
    if (-not (Get-Command $exe -ErrorAction SilentlyContinue)) {
        Write-Error "cannot find pin-navigator-bin. Run install.ps1, or put pin-navigator-bin on your PATH."
        return
    }

    $tmp = [System.IO.Path]::GetTempFileName()
    try {
        & $exe --out $tmp @Rest
        if ($LASTEXITCODE -ne 0) {
            return
        }

        if ((Get-Item -LiteralPath $tmp).Length -gt 0) {
            $dir = (Get-Content -LiteralPath $tmp -Raw -Encoding UTF8).Trim()
            if ($dir) {
                Set-Location -LiteralPath $dir
            }
        }
    } finally {
        Remove-Item -LiteralPath $tmp -ErrorAction SilentlyContinue
    }
}
