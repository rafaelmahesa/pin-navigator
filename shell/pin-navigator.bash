# Source this file from ~/.bashrc. install.ps1 copies it to ~/bin and adds the
# matching line to ~/.bashrc.
#
# The binary cannot change its parent shell's directory, so this wrapper
# collects the chosen path from a temp file and changes to it here.
#
# The binary is resolved next to this file; the PATH is only a fallback, so a
# stale pin-navigator-bin.exe elsewhere cannot shadow the installed one.

pin-navigator() {
  local exe tmp dir
  exe="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)/pin-navigator-bin.exe"
  if [ ! -f "$exe" ]; then
    # Nothing next to this file: fall back to the PATH.
    exe="pin-navigator-bin"
  fi
  if [ ! -f "$exe" ] && ! command -v "$exe" >/dev/null 2>&1; then
    printf 'pin-navigator: cannot find pin-navigator-bin. Run install.ps1, or put pin-navigator-bin on your PATH.\n' >&2
    return 1
  fi

  tmp="$(mktemp)" || return
  # Under Git Bash the exe is a Windows program, so give it a Windows path.
  if command -v cygpath >/dev/null 2>&1; then
    "$exe" --out "$(cygpath -w "$tmp")" "$@"
  else
    "$exe" --out "$tmp" "$@"
  fi
  dir="$(cat "$tmp")"
  rm -f "$tmp"

  if [ -n "$dir" ]; then
    command -v cygpath >/dev/null 2>&1 && dir="$(cygpath -u "$dir")"   # Git Bash on Windows
    cd -- "$dir" || return
  fi
}
