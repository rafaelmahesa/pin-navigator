# Source this file from $PROFILE.
# The binary cannot change its parent shell's directory, so this wrapper
# collects the chosen path from a temp file and changes to it here.

function pin-navigator {
    $tmp = [System.IO.Path]::GetTempFileName()
    try {
        & pin-navigator-bin --out $tmp
        if ((Get-Item $tmp).Length -gt 0) {
            $dir = (Get-Content -Raw -Encoding UTF8 $tmp).Trim()
            if ($dir) { Set-Location -LiteralPath $dir }
        }
    } finally {
        Remove-Item $tmp -ErrorAction SilentlyContinue
    }
}
