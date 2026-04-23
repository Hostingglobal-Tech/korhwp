#!/usr/bin/env bash
# korhwp one-shot installer
set -euo pipefail
REPO="https://github.com/Hostingglobal-Tech/korhwp"
say() { printf '\n\033[1;36m==>\033[0m %s\n' "$*"; }
err() { printf '\033[1;31m[error]\033[0m %s\n' "$*" >&2; exit 1; }

if ! command -v cargo >/dev/null 2>&1; then
  say "Rust 툴체인 설치"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
  source "$HOME/.cargo/env"
fi

say "korhwp 빌드·설치"
cargo install --git "$REPO" --locked

BIN="$HOME/.cargo/bin/korhwp"
[[ -x "$BIN" ]] || err "설치 후 $BIN 을 찾을 수 없습니다"

if ! command -v korhwp >/dev/null 2>&1; then
  RC="$HOME/.bashrc"
  [[ "${SHELL##*/}" == "zsh" ]] && RC="$HOME/.zshrc"
  grep -q 'cargo/bin' "$RC" 2>/dev/null || printf '\nexport PATH="$HOME/.cargo/bin:$PATH"\n' >> "$RC"
  export PATH="$HOME/.cargo/bin:$PATH"
fi

say "설치 확인"
"$BIN" --version
printf "\n설치 완료. 사용법:\n  korhwp <파일.hwpx>\n  korhwp <파일.hwpx> -o out.md\n  korhwp <파일.hwpx> --json\n\n"
