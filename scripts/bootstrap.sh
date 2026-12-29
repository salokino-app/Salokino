#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "$SCRIPT_DIR/.." && pwd)"
cd "$REPO_ROOT"

REQUIRED_NODE_MAJOR=24
REQUIRED_NODE_MINOR=3
REQUIRED_RUST="1.94.0"
# The tests build the extensions as WebAssembly.
WASM_TARGET="wasm32-unknown-unknown"
REQUIRED_PNPM="$(sed -n 's/.*"packageManager"[[:space:]]*:[[:space:]]*"pnpm@\([^"]*\)".*/\1/p' package.json)"

use_color=false
if [ -z "${NO_COLOR:-}" ]; then
  if [ "${FORCE_COLOR:-}" = "1" ] || { [ -t 1 ] && [ "${TERM:-dumb}" != "dumb" ]; }; then
    use_color=true
  fi
fi

if [ "$use_color" = true ]; then
  color_reset=$'\033[0m'
  color_ok=$'\033[1;32m'
  color_warn=$'\033[1;33m'
  color_fail=$'\033[1;31m'
  color_repair=$'\033[36m'
  color_heading=$'\033[1;36m'
else
  color_reset=''
  color_ok=''
  color_warn=''
  color_fail=''
  color_repair=''
  color_heading=''
fi

skip_android=false
skip_node=false
skip_pnpm=false
skip_rust=false
skip_packages=false
skip_libmpv=false
assume_yes=false
check_only=false
failures=0
node_available=false
pkg_manager=""
pkg_updated=false
pkg_config_package="pkg-config"
libmpv_package=""
jdk25_package=""
jdk17_package=""

usage() {
  cat <<'EOF'
Usage: ./scripts/bootstrap.sh [--skip-<part>...] [--yes] [--check] [--help]

Install the Salokino development prerequisites and locked dependencies.

By default the script checks and installs every documented prerequisite that is
missing: Linux packages and libmpv, Node.js through fnm, pnpm, Rust through
rustup, and the Android JDKs and SDK tools. It then installs locked dependencies.

Options:
  --skip-android, -SkipAndroid    Skip Android JDK/SDK checks and installation.
  --skip-node, -SkipNode          Skip Node.js (and pnpm) checks and installation.
  --skip-pnpm, -SkipPnpm          Skip pnpm checks and installation.
  --skip-rust, -SkipRust          Skip Rust checks and installation.
  --skip-packages, -SkipPackages  Skip OS package checks and installation.
  --skip-libmpv, -SkipLibmpv      Skip libmpv checks and installation.
  --check, -Check                 Check only; install nothing.
  --yes, -Yes                     Accept step and installer prompts (non-interactive).
  --help, -Help                   Show this help.

Run once from the repository root. The script installs missing prerequisites
with the detected package manager (apt, dnf, pacman or zypper) and official
installers (use --skip-* to leave a part untouched), installs locked JavaScript
and Rust dependencies, and is safe to re-run.
EOF
}

now_ms() {
  date +%s%3N
}

format_ms() {
  printf '%d.%03ds' "$(( $1 / 1000 ))" "$(( $1 % 1000 ))"
}

print_stage_durations() {
  printf '\n'
  heading 'Stage durations:'
  printf '  Prerequisites:           %s\n' "$prerequisite_duration"
  printf '  JavaScript dependencies: %s\n' "$javascript_duration"
  printf '  Rust dependencies:       %s\n' "$rust_duration"
  printf '  Total:                   %s\n' "$(format_ms $(( $(now_ms) - total_start )))"
}

ok() {
  printf '%sOK%s    %s\n' "$color_ok" "$color_reset" "$*"
}

warn() {
  printf '%sWARN%s  %s\n' "$color_warn" "$color_reset" "$*"
}

fail() {
  printf '%sFAIL%s  %s\n' "$color_fail" "$color_reset" "$*"
  failures=$((failures + 1))
}

repair() {
  printf '      %sRepair:%s %s\n' "$color_repair" "$color_reset" "$*"
}

repair_block() {
  local first=true
  local line
  for line in "$@"; do
    if [ "$first" = true ]; then
      printf '      %sRepair:%s %s\n' "$color_repair" "$color_reset" "$line"
      first=false
    else
      printf '        %s\n' "$line"
    fi
  done
}

heading() {
  printf '%s%s%s\n' "$color_heading" "$*" "$color_reset"
}

have() {
  command -v "$1" >/dev/null 2>&1
}

confirm() {
  local prompt="$1"
  local reply=""
  if [ "$assume_yes" = true ]; then
    return 0
  fi
  printf '  %s [y/N] ' "$prompt"
  if ! read -r reply; then
    printf '\n'
    return 1
  fi
  case "$reply" in
    y|Y|yes|YES|Yes) return 0 ;;
    *) return 1 ;;
  esac
}

confirm_section() {
  local title="$1" prompt="$2" detail="${3:-}"
  printf '\n'
  heading "$title"
  if [ -n "$detail" ]; then
    printf '  %s\n' "$detail"
  fi
  if confirm "$prompt"; then
    return 0
  fi
  printf '  Skipped.\n'
  return 1
}

shell_reload_command() {
  case "$(basename "${SHELL:-bash}")" in
    fish) printf 'source ~/.config/fish/config.fish' ;;
    zsh) printf 'source ~/.zshrc' ;;
    *) printf 'source ~/.bashrc' ;;
  esac
}

pnpm_repair() {
  local version="${1:-10.28.1}"
  local intro="install pnpm $version:"
  if [ "$node_available" = false ]; then
    intro="install Node.js 24.x with fnm first, then install pnpm $version:"
  fi
  repair_block "$intro" \
    "curl -fsSL https://get.pnpm.io/install.sh | env PNPM_VERSION=$version sh -" \
    "or: npm install -g pnpm@$version"
}

node_repair() {
  repair_block \
    "install Node.js 24.x (>=24.3 <25) with fnm:" \
    "curl -fsSL https://fnm.vercel.app/install | bash" \
    "eval \"\$(fnm env --use-on-cd --shell bash)\"" \
    "fnm install --use 24" \
    "# fallback: https://nodejs.org/dist/latest-v24.x/"
}

android_sdk_repair() {
  local sdk="${1:-$HOME/Android/Sdk}"
  repair_block "install the Android command-line tools:" \
    "export ANDROID_HOME=\"$sdk\"" \
    "mkdir -p \"\$ANDROID_HOME/cmdline-tools\"" \
    "curl -fsSL -o /tmp/commandlinetools-linux.zip https://dl.google.com/android/repository/commandlinetools-linux_latest.zip" \
    "unzip -q /tmp/commandlinetools-linux.zip -d \"\$ANDROID_HOME/cmdline-tools\"" \
    "mv \"\$ANDROID_HOME/cmdline-tools/cmdline-tools\" \"\$ANDROID_HOME/cmdline-tools/latest\"" \
    "export PATH=\"\$ANDROID_HOME/cmdline-tools/latest/bin:\$ANDROID_HOME/platform-tools:\$PATH\"" \
    "\"\$ANDROID_HOME/cmdline-tools/latest/bin/android\" --no-metrics --sdk=\"\$ANDROID_HOME\" sdk install \"platform-tools\" \"platforms/android-37.0\" \"build-tools/37.0.0\""
}

android_jdk_repair() {
  local hint
  if [ -n "$jdk25_package" ] || [ -n "$jdk17_package" ]; then
    hint="$(pkg_install_hint "${jdk25_package:-JDK 25} ${jdk17_package:-JDK 17}")"
  else
    hint="install JDK 25 and JDK 17 with your package manager"
  fi
  repair_block "install JDK 25 and JDK 17, then point JAVA_HOME at JDK 25:" \
    "$hint" \
    "export JAVA_HOME=/path/to/jdk-25" \
    "export PATH=\"\$JAVA_HOME/bin:\$PATH\""
}

pkg_install_hint() {
  case "$pkg_manager" in
    apt-get) printf 'sudo apt-get update && sudo apt-get install %s' "$*" ;;
    dnf) printf 'sudo dnf install %s' "$*" ;;
    pacman) printf 'sudo pacman -S --needed %s' "$*" ;;
    zypper) printf 'sudo zypper install %s' "$*" ;;
    *) printf 'install %s with your package manager' "$*" ;;
  esac
}

pkg_update() {
  if [ "$pkg_manager" != "apt-get" ] || [ "$pkg_updated" = true ]; then
    return 0
  fi
  if run_root apt-get update; then
    pkg_updated=true
  else
    return 1
  fi
}

pkg_install() {
  [ -n "$pkg_manager" ] || return 1
  case "$pkg_manager" in
    apt-get) run_root env DEBIAN_FRONTEND=noninteractive apt-get install -y "$@" ;;
    dnf) run_root dnf install -y "$@" ;;
    pacman) run_root pacman -S --needed --noconfirm "$@" ;;
    zypper) run_root zypper --non-interactive install "$@" ;;
  esac
}

pkg_installed() {
  local package="$1"
  case "$pkg_manager" in
    apt-get) [[ "$(dpkg-query -W -f='${Status}' "$package" 2>/dev/null || true)" == *"install ok installed"* ]] ;;
    dnf) rpm -q "$package" >/dev/null 2>&1 ;;
    pacman)
      if [ "$package" = "base-devel" ]; then
        pacman -Qg base-devel >/dev/null 2>&1
      else
        pacman -Q "$package" >/dev/null 2>&1
      fi
      ;;
    zypper) rpm -q "$package" >/dev/null 2>&1 ;;
    *) return 1 ;;
  esac
}

run_root() {
  if [ "$(id -u)" -eq 0 ]; then
    "$@"
  elif have sudo; then
    sudo "$@"
  else
    return 1
  fi
}

find_jdk_home() {
  local major="$1"
  local dir
  for dir in /usr/lib/jvm/* /usr/lib64/jvm/*; do
    [ -d "$dir" ] || continue
    [ -x "$dir/bin/java" ] || continue
    if [ "$(java_home_major "$dir" 2>/dev/null)" = "$major" ]; then
      printf '%s\n' "$dir"
      return 0
    fi
  done
  return 1
}

load_tool_paths() {
  local dir
  for dir in "$HOME/.local/share/fnm" "$HOME/.local/share/pnpm" "$HOME/.cargo/bin"; do
    [ -d "$dir" ] && export PATH="$dir:$PATH"
  done
  if have fnm; then
    eval "$(fnm env --use-on-cd --shell bash 2>/dev/null)" 2>/dev/null || true
  fi
  export PNPM_HOME="${PNPM_HOME:-$HOME/.local/share/pnpm}"
  if [ -f "$HOME/.cargo/env" ]; then
    . "$HOME/.cargo/env"
  fi
  if [ -z "${JAVA_HOME:-}" ]; then
    local found_java_home
    found_java_home="$(find_jdk_home 25 || true)"
    if [ -n "$found_java_home" ]; then
      export JAVA_HOME="$found_java_home"
      export PATH="$JAVA_HOME/bin:$PATH"
    fi
  fi
  if [ -z "${ANDROID_HOME:-}" ]; then
    if [ -n "${ANDROID_SDK_ROOT:-}" ]; then
      export ANDROID_HOME="$ANDROID_SDK_ROOT"
    elif [ -d "$HOME/Android/Sdk" ]; then
      export ANDROID_HOME="$HOME/Android/Sdk"
    fi
  fi
  if [ -n "${ANDROID_HOME:-}" ]; then
    export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$PATH"
  fi
  hash -r 2>/dev/null || true
}

java_home_version() {
  local java_home="$1"
  [ -x "$java_home/bin/java" ] || return 1
  local version=""
  if [ -r "$java_home/release" ]; then
    version="$(awk -F'"' '/^JAVA_VERSION=/{print $2; exit}' "$java_home/release")"
  fi
  if [ -z "$version" ]; then
    version="$("$java_home/bin/java" -version 2>&1 | awk -F'"' '/version/ {print $2; exit}')"
  fi
  printf '%s' "$version"
}

java_home_major() {
  local version
  version="$(java_home_version "$1")" || return 1
  local major="${version%%.*}"
  if [ "$major" = "1" ]; then
    major="$(printf '%s' "$version" | cut -d. -f2)"
  fi
  printf '%s' "$major"
}

node_version_supported() {
  [[ "$1" =~ ^([0-9]+)\.([0-9]+)\. ]] || return 1
  [ "${BASH_REMATCH[1]}" -eq "$REQUIRED_NODE_MAJOR" ] && [ "${BASH_REMATCH[2]}" -ge "$REQUIRED_NODE_MINOR" ]
}

node_version_ok() {
  have node || return 1
  node_version_supported "$(node --version 2>/dev/null | tr -d 'v\r')"
}

pnpm_version_ok() {
  have pnpm || return 1
  local version
  version="$(pnpm --version 2>/dev/null | tr -d '\r' | sed -n '1p')"
  [ -n "$REQUIRED_PNPM" ] && [ "$version" = "$REQUIRED_PNPM" ]
}

rust_version_ok() {
  have rustc || return 1
  have rustup || return 1
  local version
  version="$(rustc --version 2>/dev/null | awk '{print $2}')"
  version_ge "$version" "$REQUIRED_RUST"
}

wasm_target_ok() {
  have rustup || return 1
  rustup target list --installed 2>/dev/null | grep -qx "$WASM_TARGET"
}

java25_ok() {
  [ -n "${JAVA_HOME:-}" ] || return 1
  [ "$(java_home_major "$JAVA_HOME" 2>/dev/null)" = "25" ]
}

populate_missing_packages() {
  missing_packages=()
  local package
  for package in "${required_packages[@]}"; do
    pkg_installed "$package" || missing_packages+=("$package")
  done
}

android_system_image_present() {
  local root="$1/system-images/android-37.0"
  [ -d "$root" ] && [ -n "$(find "$root" -name system.img -type f -print -quit 2>/dev/null)" ]
}

collect_android_missing_packages() {
  local sdk="$1" include_optional="$2"
  android_missing=()
  [ -d "$sdk/platforms/android-37.0" ] || android_missing+=("platforms;android-37.0")
  [ -d "$sdk/build-tools/37.0.0" ] || android_missing+=("build-tools;37.0.0")
  [ -f "$sdk/platform-tools/adb" ] || android_missing+=("platform-tools")
  if [ "$include_optional" = true ]; then
    [ -d "$sdk/ndk/27.1.12297006" ] || android_missing+=("ndk;27.1.12297006")
    [ -d "$sdk/cmake/3.22.1" ] || android_missing+=("cmake;3.22.1")
    { [ -x "$sdk/emulator/emulator" ] || have emulator; } || android_missing+=("emulator")
    android_system_image_present "$sdk" || android_missing+=("system-images;android-37.0;google_apis;x86_64")
  fi
}

find_android_cli() {
  local sdk="$1"
  if [ -x "$sdk/cmdline-tools/latest/bin/android" ]; then
    printf '%s\n' "$sdk/cmdline-tools/latest/bin/android"
  elif have android; then
    command -v android
  else
    return 1
  fi
}

install_package_set() {
  local title="$1" prompt="$2"
  shift 2
  local packages=("$@")
  printf '\n'
  heading "$title"
  printf '  %s\n' "${packages[*]}"
  if ! confirm "$prompt"; then
    printf '  Skipped.\n'
    return 0
  fi
  if pkg_update && pkg_install "${packages[@]}"; then
    return 0
  fi
  printf '  Package installation failed; the checks below report what is still missing.\n'
}

install_android_cmdline_tools() {
  local sdk="$1"
  local tmp_dir zip status=0
  tmp_dir="$(mktemp -d "${TMPDIR:-/tmp}/salokino-android.XXXXXX")" || return 1
  zip="$tmp_dir/commandlinetools-linux.zip"
  if curl -fsSL -o "$zip" https://dl.google.com/android/repository/commandlinetools-linux_latest.zip \
    && unzip -qo "$zip" -d "$tmp_dir" \
    && [ -d "$tmp_dir/cmdline-tools" ]; then
    mkdir -p "$sdk/cmdline-tools"
    rm -rf "$sdk/cmdline-tools/latest"
    mv "$tmp_dir/cmdline-tools" "$sdk/cmdline-tools/latest"
    status=$?
  else
    status=1
  fi
  rm -rf "$tmp_dir"
  return "$status"
}

install_prerequisites() {
  local android_sdk sdk_status
  local android_cli=""
  local java25_home java17_home
  local jdk_packages=()
  local sdk_packages=()
  local android_packages=()
  load_tool_paths

  if [ "$skip_packages" = false ] && [ -n "$pkg_manager" ]; then
    populate_missing_packages
    if [ "${#missing_packages[@]}" -gt 0 ]; then
      install_package_set 'Installing Linux packages' 'Install these Linux packages?' "${missing_packages[@]}"
    fi
  fi

  if [ "$skip_node" = false ] && ! node_version_ok; then
    if confirm_section 'Installing Node.js 24.x with fnm' 'Install Node.js 24.x with fnm?'; then
      if ! have fnm && have curl; then
        curl -fsSL https://fnm.vercel.app/install | bash || true
        export PATH="$HOME/.local/share/fnm:$PATH"
      fi
      if have fnm; then
        eval "$(fnm env --use-on-cd --shell bash 2>/dev/null)" 2>/dev/null || true
        fnm install --use 24 || true
        eval "$(fnm env --use-on-cd --shell bash 2>/dev/null)" 2>/dev/null || true
      else
        printf '  Could not install fnm; the checks below report the missing Node.js prerequisite.\n'
      fi
      hash -r 2>/dev/null || true
    fi
  fi

  if [ "$skip_pnpm" = false ] && ! pnpm_version_ok; then
    if confirm_section "Installing pnpm $REQUIRED_PNPM" "Install pnpm $REQUIRED_PNPM?"; then
      if [ -n "$REQUIRED_PNPM" ] && have curl; then
        export PNPM_HOME="${PNPM_HOME:-$HOME/.local/share/pnpm}"
        curl -fsSL https://get.pnpm.io/install.sh | env PNPM_VERSION="$REQUIRED_PNPM" sh - || true
        export PATH="$PNPM_HOME:$HOME/.local/share/pnpm:$PATH"
        hash -r 2>/dev/null || true
      fi
      if ! pnpm_version_ok && [ -n "$REQUIRED_PNPM" ] && have npm; then
        npm install -g "pnpm@$REQUIRED_PNPM" || true
        hash -r 2>/dev/null || true
      fi
    fi
  fi

  if [ "$skip_rust" = false ] && ! rust_version_ok; then
    if confirm_section 'Installing Rust through rustup' 'Install Rust through rustup?'; then
      if have rustup; then
        rustup toolchain install stable || true
        rustup default stable || true
      elif have curl; then
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y || true
      else
        printf '  curl is unavailable; install Rust through rustup manually.\n'
      fi
      if [ -f "$HOME/.cargo/env" ]; then
        . "$HOME/.cargo/env"
      fi
      if [ -d "$HOME/.cargo/bin" ]; then
        export PATH="$HOME/.cargo/bin:$PATH"
      fi
      hash -r 2>/dev/null || true
    fi
  fi

  if [ "$skip_rust" = false ] && rust_version_ok && ! wasm_target_ok; then
    if confirm_section 'Rust WebAssembly target' "Add the $WASM_TARGET target?"; then
      rustup target add "$WASM_TARGET" || true
    fi
  fi

  if [ "$skip_android" = false ]; then
    java25_home="$(find_jdk_home 25 || true)"
    java17_home="$(find_jdk_home 17 || true)"
    if ! java25_ok && [ -z "$java25_home" ] && [ -n "$jdk25_package" ]; then
      jdk_packages+=("$jdk25_package")
    fi
    if [ -z "$java17_home" ] && [ -n "$jdk17_package" ]; then
      jdk_packages+=("$jdk17_package")
    fi
    if [ "${#jdk_packages[@]}" -gt 0 ]; then
      if [ "$skip_packages" = true ]; then
        printf '\n  Skipping missing JDK packages (--skip-packages): %s\n' "${jdk_packages[*]}"
      else
        install_package_set 'Installing Android JDKs' 'Install missing Android JDKs?' "${jdk_packages[@]}"
      fi
    fi
    if ! java25_ok; then
      java25_home="$(find_jdk_home 25 || true)"
      if [ -n "$java25_home" ]; then
        export JAVA_HOME="$java25_home"
        export PATH="$JAVA_HOME/bin:$PATH"
        hash -r 2>/dev/null || true
      fi
    fi

    android_sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
    if [ -z "$android_sdk" ]; then
      android_sdk="$HOME/Android/Sdk"
    fi
    if [ -z "${ANDROID_HOME:-}" ]; then
      export ANDROID_HOME="$android_sdk"
    fi

    android_cli="$(find_android_cli "$android_sdk" || true)"
    if [ ! -x "$android_cli" ]; then
      if confirm_section 'Installing Android command-line tools' 'Install Android command-line tools?'; then
        if have curl && have unzip; then
          if install_android_cmdline_tools "$android_sdk"; then
            android_cli="$android_sdk/cmdline-tools/latest/bin/android"
          else
            printf '  Android command-line tools installation failed.\n'
          fi
        else
          printf '  curl or unzip is unavailable; install the Android command-line tools manually.\n'
        fi
      fi
    fi
    export PATH="$android_sdk/cmdline-tools/latest/bin:$android_sdk/platform-tools:$PATH"
    hash -r 2>/dev/null || true

    if [ -x "$android_cli" ]; then
      collect_android_missing_packages "$android_sdk" true
      sdk_packages=("${android_missing[@]}")
      if [ "${#sdk_packages[@]}" -gt 0 ]; then
        if confirm_section 'Installing Android SDK packages' 'Install missing Android SDK packages?' "${sdk_packages[*]}"; then
          android_packages=("${sdk_packages[@]//;/\/}")
          sdk_status=0
          (yes || true) | "$android_cli" --no-metrics --sdk="$android_sdk" sdk install "${android_packages[@]}" || sdk_status=$?
          if [ "$sdk_status" -ne 0 ]; then
            printf '  Android SDK package installation failed.\n'
          fi
        fi
      fi
    else
      printf '  Android CLI is unavailable; the checks below report the missing Android prerequisites.\n'
    fi
    export PATH="$android_sdk/platform-tools:$android_sdk/cmdline-tools/latest/bin:$PATH"
    hash -r 2>/dev/null || true
  fi
}

version_ge() {
  [ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | sed -n '1p')" = "$2" ]
}

check_ignored() {
  local path="$1"
  local status=0
  local output=""
  output="$(git -c "safe.directory=$REPO_ROOT" -C "$REPO_ROOT" check-ignore -q --no-index -- "$path" 2>&1)" || status=$?
  if [ "$status" -eq 0 ]; then
    ok "$path is ignored by Git"
  elif [ "$status" -eq 1 ]; then
    fail "$path is not ignored by Git"
    repair "restore the matching rule in .gitignore or apps/mobile/.gitignore"
  else
    fail "Git could not check whether $path is ignored (exit $status)"
    if [ -n "$output" ]; then
      printf '%s\n' "$output" | sed 's/^/      /'
    fi
    if [[ "$output" == *"dubious ownership"* ]]; then
      repair_block "add this repository as a safe Git directory:" \
        "git config --global --add safe.directory \"$REPO_ROOT\""
    else
      repair "fix the Git error above, then rerun ./scripts/bootstrap.sh"
    fi
  fi
}

check_android() {
  local android_sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
  local sdk_ready=false
  local android_cli=""
  local android_cli_command="android"
  local missing_sdk_packages=()
  local quoted_packages
  local java_version
  local java_ready=false
  local gradlew
  local temp_project=""
  local gradle_args=()
  local toolchain_output
  local toolchain_status

  printf '\n'
  heading 'Android prerequisites'

  if [ -z "$android_sdk" ]; then
    fail "ANDROID_HOME (or ANDROID_SDK_ROOT) is not set"
    android_sdk_repair
  elif [ ! -d "$android_sdk" ]; then
    fail "Android SDK directory does not exist: $android_sdk"
    android_sdk_repair "$android_sdk"
  else
    ok "Android SDK: $android_sdk"
    sdk_ready=true
  fi

  if [ "$sdk_ready" = true ]; then
    android_cli="$(find_android_cli "$android_sdk" || true)"
    if [ -n "$android_cli" ]; then
      ok "Android CLI: $android_cli"
    else
      fail "Android CLI not found under $android_sdk/cmdline-tools/latest/bin or on PATH"
      android_sdk_repair "$android_sdk"
    fi
  fi
  android_cli_command="${android_cli:-android}"

  if [ -n "$android_cli" ]; then
    collect_android_missing_packages "$android_sdk" false
    missing_sdk_packages=("${android_missing[@]}")
    if [ "${#missing_sdk_packages[@]}" -eq 0 ]; then
      ok "Android SDK packages: platforms;android-37.0, build-tools;37.0.0, platform-tools"
    else
      fail "missing Android SDK packages: ${missing_sdk_packages[*]}"
      printf -v quoted_packages ' "%s"' "${missing_sdk_packages[@]/;/\/}"
      repair "\"$android_cli_command\" --no-metrics --sdk=\"$android_sdk\" sdk install$quoted_packages"
    fi

    if [ -s "$android_sdk/licenses/android-sdk-license" ]; then
      ok "Android SDK licenses accepted"
    else
      fail "Android SDK licenses are not accepted"
      repair "accept the Android SDK licences when prompted, then rerun ./scripts/bootstrap.sh"
    fi

    local sdk_install="\"$android_cli_command\" --no-metrics --sdk=\"$android_sdk\" sdk install"
    local optional_checks=(
      "ndk;27.1.12297006|NDK 27.1.12297006|NDK 27.1.12297006 is not installed (needed to build the Android app)"
      "cmake;3.22.1|CMake 3.22.1|CMake 3.22.1 is not installed (needed to build the Android app)"
      "emulator|Android emulator|Android emulator is not installed"
      "system-images;android-37.0;google_apis;x86_64|API 37 emulator system image|API 37 emulator system image is not installed"
    )
    collect_android_missing_packages "$android_sdk" true
    local optional_check id label missing
    for optional_check in "${optional_checks[@]}"; do
      IFS='|' read -r id label missing <<< "$optional_check"
      if [[ " ${android_missing[*]} " == *" $id "* ]]; then
        warn "$missing"
        repair "$sdk_install \"${id//;/\/}\""
      else
        ok "$label"
      fi
    done
  fi

  if [ "$sdk_ready" = true ]; then
    if have adb; then
      ok "adb on PATH ($(adb version 2>/dev/null | sed -n '1p'))"
    else
      fail "adb is not on PATH"
      repair "export PATH=\"$android_sdk/platform-tools:\$PATH\""
    fi
  fi

  if [ -z "${JAVA_HOME:-}" ]; then
    fail "JAVA_HOME is not set; point it at JDK 25"
    android_jdk_repair
  elif [ ! -x "$JAVA_HOME/bin/java" ]; then
    fail "JAVA_HOME does not contain bin/java: $JAVA_HOME"
    android_jdk_repair
  else
    java_version="$(java_home_version "$JAVA_HOME" || true)"
    if [ "$(java_home_major "$JAVA_HOME" 2>/dev/null)" = "25" ]; then
      ok "JAVA_HOME is JDK $java_version"
      java_ready=true
    else
      fail "JAVA_HOME is JDK ${java_version:-unknown}; the Gradle daemon needs JDK 25"
      android_jdk_repair
    fi
  fi

  if [ "$java_ready" = true ]; then
    gradlew="$REPO_ROOT/apps/mobile/android/gradlew"
    gradle_args=(--no-daemon -q javaToolchains)
    if [ ! -f "$gradlew" ]; then
      fail "Gradle wrapper not found: $gradlew"
    else
      temp_project="$(mktemp -d "${TMPDIR:-/tmp}/salokino-toolchain.XXXXXX")"
      printf "rootProject.name = 'salokino-toolchain-check'\n" > "$temp_project/settings.gradle"
      if toolchain_output="$(cd "$temp_project" && "$gradlew" "${gradle_args[@]}" 2>&1)"; then
        toolchain_status=0
      else
        toolchain_status=$?
      fi
      rm -rf "$temp_project"
      if [ "$toolchain_status" -ne 0 ]; then
        fail "Gradle javaToolchains failed (exit $toolchain_status)"
        printf '%s\n' "$toolchain_output" | tail -n 20 | sed 's/^/      /'
        repair_block "install JDK 17 and rerun:" \
          "$(pkg_install_hint "${jdk17_package:-JDK 17}")" \
          "./scripts/bootstrap.sh"
      elif grep -Eiq 'Language Version:[[:space:]]*17([^0-9]|$)' <<< "$toolchain_output"; then
        ok "Gradle detects JDK 17 (checked with a minimal project)"
      else
        fail "Gradle does not list a JDK 17 toolchain"
        printf '%s\n' "$toolchain_output" | tail -n 20 | sed 's/^/      /'
        repair_block "install JDK 17 or point Gradle at it:" \
          "$(pkg_install_hint "${jdk17_package:-JDK 17}")" \
          "# or add the JDK 17 path to org.gradle.java.installations.paths"
      fi
    fi
  fi
}

for arg in "$@"; do
  case "$arg" in
    --skip-android|-SkipAndroid) skip_android=true ;;
    --skip-node|-SkipNode) skip_node=true ;;
    --skip-pnpm|-SkipPnpm) skip_pnpm=true ;;
    --skip-rust|-SkipRust) skip_rust=true ;;
    --skip-packages|-SkipPackages) skip_packages=true ;;
    --skip-libmpv|-SkipLibmpv) skip_libmpv=true ;;
    --yes|-Yes) assume_yes=true ;;
    --check|-Check) check_only=true ;;
    --help|-Help) usage; exit 0 ;;
    *)
      printf 'Unknown option: %s\n\n' "$arg" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [ "$skip_node" = true ]; then
  skip_pnpm=true
fi

total_start="$(now_ms)"
prerequisite_start="$total_start"

heading 'Salokino contributor bootstrap'
printf 'Repository: %s\n' "$REPO_ROOT"
case "$REPO_ROOT" in
  *"/My Drive/"*|*OneDrive*|*"/Dropbox/"*|*"/Google Drive/"*|*"/iCloud Drive/"*)
    warn "This checkout is on a cloud-synced path. pnpm install can fail or hang; use a local disk."
    ;;
esac
if [ "$skip_android" = false ]; then
  printf 'Android checks: enabled\n'
else
  printf 'Android checks: skipped (--skip-android)\n'
fi
skipped_parts=""
[ "$skip_packages" = true ] && skipped_parts+=" packages"
[ "$skip_libmpv" = true ] && skipped_parts+=" libmpv"
[ "$skip_node" = true ] && skipped_parts+=" node pnpm"
[ "$skip_pnpm" = true ] && [ "$skip_node" = false ] && skipped_parts+=" pnpm"
[ "$skip_rust" = true ] && skipped_parts+=" rust"
if [ -n "$skipped_parts" ]; then
  printf 'Skipping:%s\n' "$skipped_parts"
fi
if [ "$check_only" = true ]; then
  printf 'Mode: check only\n'
fi

printf '\n'
heading 'Prerequisites'

for manager in apt-get dnf pacman zypper; do
  if have "$manager"; then
    pkg_manager="$manager"
    break
  fi
done
if [ -n "$pkg_manager" ]; then
  ok "Package manager: $pkg_manager"
else
  warn "No supported package manager (apt, dnf, pacman, zypper); skipping OS package installation."
fi

case "$pkg_manager" in
  apt-get)
    base_required_packages=(build-essential pkg-config curl ca-certificates unzip git libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf)
    libmpv_package=libmpv-dev; jdk25_package=openjdk-25-jdk; jdk17_package=openjdk-17-jdk
    ;;
  dnf)
    base_required_packages=(gcc gcc-c++ make pkgconf-pkg-config curl ca-certificates unzip git webkit2gtk4.1-devel libappindicator-gtk3-devel librsvg2-devel patchelf)
    pkg_config_package=pkgconf-pkg-config
    libmpv_package=mpv-devel; jdk25_package=java-25-openjdk-devel; jdk17_package=java-17-openjdk-devel
    ;;
  pacman)
    base_required_packages=(base-devel pkgconf curl ca-certificates unzip git webkit2gtk-4.1 libayatana-appindicator librsvg patchelf)
    pkg_config_package=pkgconf
    libmpv_package=mpv; jdk25_package=jdk25-openjdk; jdk17_package=jdk17-openjdk
    ;;
  zypper)
    base_required_packages=(gcc gcc-c++ make pkg-config curl ca-certificates unzip git webkit2gtk4.1-devel libappindicator3-devel librsvg-devel patchelf)
    libmpv_package=mpv-devel; jdk25_package=java-25-openjdk-devel; jdk17_package=java-17-openjdk-devel
    ;;
esac
required_packages=("${base_required_packages[@]}")
if [ "$skip_libmpv" = false ] && [ -n "$libmpv_package" ]; then
  required_packages+=("$libmpv_package")
fi

if [ "$check_only" = false ]; then
  if confirm "Install missing prerequisites now?"; then
    install_prerequisites
  else
    printf '  Skipped prerequisite installation.\n'
  fi
fi
load_tool_paths

if have git; then
  ok "git $(git --version | awk '{print $3}')"
else
  fail "git is not installed"
  repair "$(pkg_install_hint git)"
fi

if [ "$skip_packages" = false ] && [ -n "$pkg_manager" ]; then
  populate_missing_packages
  if [ "${#missing_packages[@]}" -eq 0 ]; then
    ok "Linux build packages (Tauri)"
  else
    fail "missing Linux packages: ${missing_packages[*]}"
    repair "$(pkg_install_hint "${missing_packages[@]}")"
  fi
fi

if [ "$skip_libmpv" = false ] && [ "$skip_packages" = false ]; then
  if have pkg-config; then
    if pkg-config --exists mpv; then
      ok "pkg-config finds mpv $(pkg-config --modversion mpv 2>/dev/null)"
    else
      fail "pkg-config cannot find mpv; libmpv development files are missing"
      repair "$(pkg_install_hint "${libmpv_package:-libmpv}")"
    fi
  else
    fail "pkg-config is not installed; libmpv cannot be discovered"
    repair "$(pkg_install_hint "$pkg_config_package ${libmpv_package:-libmpv}")"
  fi
fi

if [ "$skip_node" = false ]; then
  if have node; then
    node_available=true
    node_version="$(node --version 2>/dev/null | tr -d 'v\r')"
    if node_version_supported "$node_version"; then
      ok "Node.js $node_version (>=24.3 <25)"
    elif [[ "$node_version" =~ ^[0-9]+\.[0-9]+\. ]]; then
      fail "Node.js $node_version found; need >=24.3 <25"
      node_repair
    else
      fail "cannot parse the Node.js version: ${node_version:-unknown}"
      node_repair
    fi
  else
    fail "Node.js is not installed; need >=24.3 <25"
    node_repair
  fi
fi

if [ "$skip_pnpm" = false ]; then
  if [ -z "$REQUIRED_PNPM" ]; then
    fail "cannot read the pnpm version from package.json"
    repair "restore the packageManager field, for example \"pnpm@10.28.1\""
  fi

  if have pnpm; then
    pnpm_version="$(pnpm --version 2>/dev/null | tr -d '\r' | sed -n '1p')"
    if [ -n "$REQUIRED_PNPM" ] && [ "$pnpm_version" = "$REQUIRED_PNPM" ]; then
      ok "pnpm $pnpm_version"
    else
      fail "pnpm ${pnpm_version:-unknown} found; need exactly ${REQUIRED_PNPM:-the version in package.json}"
      pnpm_repair "${REQUIRED_PNPM:-10.28.1}"
    fi
  else
    fail "pnpm is not installed; need exactly ${REQUIRED_PNPM:-the version in package.json}"
    pnpm_repair "${REQUIRED_PNPM:-10.28.1}"
  fi
fi

if [ "$skip_rust" = false ]; then
  if have rustc && have rustup; then
    rust_version="$(rustc --version | awk '{print $2}')"
    if version_ge "$rust_version" "$REQUIRED_RUST"; then
      ok "Rust $rust_version through rustup (>=1.94)"
      if wasm_target_ok; then
        ok "Rust target $WASM_TARGET"
      else
        fail "Rust target $WASM_TARGET is missing"
        repair "rustup target add $WASM_TARGET"
      fi
    else
      fail "Rust $rust_version found through rustup; need >=1.94"
      repair "rustup update stable"
    fi
  elif have rustc; then
    fail "rustc is installed but rustup is missing; Rust must come through rustup"
    repair "install rustup from https://rustup.rs and select the stable toolchain"
  else
    fail "Rust/rustup is not installed; need Rust >=1.94 through rustup"
    repair_block "install Rust through rustup:" \
      "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh" \
      "source \"\$HOME/.cargo/env\""
  fi
fi

if have git; then
  for ignored_path in .env apps/mobile/android/local.properties demo-library/; do
    check_ignored "$ignored_path"
  done
fi

if [ "$skip_android" = false ]; then
  check_android
fi

prerequisite_duration="$(format_ms $(( $(now_ms) - prerequisite_start )))"

if [ "$failures" -ne 0 ]; then
  printf '\n%d prerequisite check(s) failed. Fix the failures above and rerun.\n' "$failures"
  javascript_duration="skipped (prerequisite failures)"
  rust_duration="skipped (prerequisite failures)"
  print_stage_durations
  exit 1
fi

javascript_duration="skipped"
rust_duration="skipped"
if [ "$check_only" = true ]; then
  javascript_duration="skipped (--check)"
  rust_duration="skipped (--check)"
else
  if [ "$skip_node" = true ]; then
    javascript_duration="skipped (--skip-node)"
  elif [ "$skip_pnpm" = true ]; then
    javascript_duration="skipped (--skip-pnpm)"
  fi
  if [ "$skip_rust" = true ]; then
    rust_duration="skipped (--skip-rust)"
  fi
fi

if [ "$check_only" = false ] && [ "$skip_pnpm" = false ]; then
  if confirm_section 'JavaScript dependencies' 'Run pnpm install --frozen-lockfile?'; then
    javascript_start="$(now_ms)"
    javascript_install_status=0
    if [ -d "$REPO_ROOT/node_modules" ]; then
      offline_log="$(mktemp "${TMPDIR:-/tmp}/salokino-pnpm.XXXXXX")"
      if pnpm install --frozen-lockfile --offline >"$offline_log" 2>&1; then
        rm -f "$offline_log"
      else
        rm -f "$offline_log"
        printf '  Some packages are missing from the pnpm store; retrying online.\n'
        pnpm install --frozen-lockfile || javascript_install_status=$?
      fi
    else
      pnpm install --frozen-lockfile || javascript_install_status=$?
    fi
    javascript_duration="$(format_ms $(( $(now_ms) - javascript_start )))"
    if [ "$javascript_install_status" -eq 0 ]; then
      ok "pnpm install --frozen-lockfile"
    else
      fail "pnpm install --frozen-lockfile failed"
      repair_block "remove incomplete pnpm temp directories, then rerun:" \
        "find node_modules -maxdepth 1 -type d -name '*_tmp_*' -exec rm -rf {} + 2>/dev/null || true" \
        "./scripts/bootstrap.sh"
      repair "if the checkout is on a cloud-synced drive, move it to a local disk"
      rust_duration="skipped (JavaScript install failed)"
      print_stage_durations
      exit 1
    fi
  else
    javascript_duration="skipped (declined)"
  fi
fi

if [ "$check_only" = false ] && [ "$skip_rust" = false ]; then
  if confirm_section 'Rust dependencies' 'Run cargo fetch --locked?'; then
    rust_start="$(now_ms)"
    if cargo fetch --locked; then
      rust_duration="$(format_ms $(( $(now_ms) - rust_start )))"
      ok "cargo fetch --locked"
    else
      rust_duration="$(format_ms $(( $(now_ms) - rust_start )))"
      fail "cargo fetch --locked failed"
      repair "fix the error above, then rerun ./scripts/bootstrap.sh"
      print_stage_durations
      exit 1
    fi
  else
    rust_duration="skipped (declined)"
  fi
fi

print_stage_durations

printf '\n'
heading 'Next commands (from the repository root):'
cat <<'EOF'
  Desktop development:    pnpm desktop:dev
  All tests:              pnpm test
  Mobile Metro server:    pnpm --filter mobile-app start
  Android build/install:  pnpm --filter mobile-app android --no-packager
EOF

if [ "$check_only" = false ]; then
  printf '\n%sShell setup:%s Apply updated tool paths in this shell (or the equivalent for your shell):\n' "$color_heading" "$color_reset"
  printf '  %s\n' "$(shell_reload_command)"
fi
