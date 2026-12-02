# Source this file from ~/.bashrc.
# The binary cannot change its parent shell's directory, so this wrapper
# collects the chosen path from a temp file and changes to it here.

pin-navigator() {
  local tmp dir
  tmp="$(mktemp)" || return
  pin-navigator-bin --out "$tmp"
  dir="$(cat "$tmp")"
  rm -f "$tmp"
  if [ -n "$dir" ]; then
    command -v cygpath >/dev/null 2>&1 && dir="$(cygpath -u "$dir")"   # Git Bash on Windows
    cd -- "$dir"
  fi
}
