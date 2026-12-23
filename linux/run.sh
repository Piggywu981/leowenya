#!/usr/bin/env bash
set -euo pipefail
# shellcheck source=linux/common.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/common.sh"

mode=play
prepare_mode=
print_env=0
game=
game_dir=
while (($#)); do
    case $1 in
        --dry-run|--config|--prepare|--prepare-shaders|--translate)
            [[ $mode == play ]] || die 'Choose only one of --dry-run, --config or --prepare.'
            mode=${1#--}
            if [[ $mode == prepare ]]; then
                shift
                case ${1:-} in
                    full|balanced|fast) prepare_mode=$1 ;;
                    *) die '--prepare requires full, balanced or fast.' ;;
                esac
            fi ;;
        --print-env) print_env=1 ;;
        -h|--help)
            echo 'Usage: bash linux/run.sh [--print-env] [--dry-run] GAME_EXE_OR_DIR [-- leowenya run options...]'
            echo '       bash linux/run.sh [--print-env] --prepare full|balanced|fast GAME_EXE_OR_DIR'
            echo '       bash linux/run.sh [--print-env] --config'
            echo '       bash linux/run.sh [--print-env] --prepare-shaders|--translate GAME_DIR [-- options...]'
            echo 'Preparation scans the game directory without starting gameplay.'
            echo 'Only --print-env skips Wine/Proton. --dry-run loads the title and stops after import binding.'
            exit 0 ;;
        --)
            [[ $mode != prepare ]] || die '--prepare takes no additional arguments.'
            shift; break ;;
        -*) die "Unknown option $1. Put leowenya run options after --." ;;
        *) [[ -z $game ]] || die 'Pass one game path.'; game=$1 ;;
    esac
    shift
done

if [[ $mode == config ]]; then
    [[ -z $game && $# == 0 ]] || die '--config takes no game path or additional arguments.'
    args=(config)
else
    game=${game:-${LEOWENYA_GAME_EXE:-}}
    [[ -n $game ]] || die 'Pass the game executable or folder, or set LEOWENYA_GAME_EXE.'
    [[ $game != *$'\r'* && $game != *$'\n'* ]] || die 'Invalid game path.'
    if [[ $mode == prepare-shaders || $mode == translate ]]; then
        [[ $game == /* ]] || die 'Use an absolute Linux path for the game.'
    fi
    if [[ -d $game ]]; then
        [[ -f $game/game_scarlett_master.exe ]] || game=$game/game
        game=$game/game_scarlett_master.exe
    fi
    [[ -f $game && -r $game ]] || die "Game executable missing or unreadable: $game"
    [[ ${game,,} == *.exe ]] || die 'Choose the game executable (.exe) or its folder.'
    game=$(linux_path "$game")
    game_dir=$(dirname -- "$game")
    export LEOWENYA_GAME_DIR
    LEOWENYA_GAME_DIR=$(wine_path "$game_dir")
    if [[ $mode == prepare-shaders || $mode == translate ]]; then
        args=("$mode" "$LEOWENYA_GAME_DIR" "$@")
    elif [[ $mode == prepare ]]; then
        # Scan the same directory the Windows launcher uses, including archives
        # alongside the executable, even when passed a parent or the file itself.
        args=(prepare-shaders "$(wine_path "$game_dir")" --prepare-mode "$prepare_mode")
    else
        # Only the wrapper controls execution. The second separator belongs to
        # clap and everything beyond it is a literal argument for the title.
        for arg in "$@"; do
            [[ $arg != -- ]] || break
            [[ $arg != --execute && $arg != --execute=* ]] || die 'Do not forward --execute. Omit --dry-run to play.'
        done
        args=(run "$(wine_path "$game")")
        if [[ $mode == play ]]; then args+=(--execute); fi
        args+=("$@")
    fi
fi

preflight
export LEOWENYA_DATA_DIR LEOWENYA_CACHE_DIR LEOWENYA_SHADER_REPLACE
LEOWENYA_DATA_DIR=$(wine_path "$data")
LEOWENYA_CACHE_DIR=$(wine_path "$cache")
LEOWENYA_SHADER_REPLACE=$(wine_path "$shaders")
# Some Proton builds lose the Windows process's stderr. An explicitly
# empty override disables the extra log, including under Proton.
if [[ $runner == proton ]]; then
    export LEOWENYA_LOG_FILE=${LEOWENYA_LOG_FILE-"$cache/last-run.log"}
fi
# Check before linux_path resolves links. A redirected log must not
# truncate an unrelated file or block launch on a pipe.
if [[ ${LEOWENYA_LOG_FILE:-} == /* && ( -L $LEOWENYA_LOG_FILE || ( -e $LEOWENYA_LOG_FILE && ! -f $LEOWENYA_LOG_FILE ) ) ]]; then
    printf 'Skipping non-regular Leowenya log: %s\n' "$LEOWENYA_LOG_FILE" >&2
    export LEOWENYA_LOG_FILE=
fi
if ((!print_env)) && [[ -n ${LEOWENYA_LOG_FILE:-} ]]; then
    printf 'Leowenya log: %s\n' "$LEOWENYA_LOG_FILE" >&2
fi
# Match the desktop launcher's FSR search order for direct and legacy launches.
# An explicit override (including an empty value) always wins.
if [[ ! -v LEOWENYA_FSR_PATH ]]; then
    fsr_loader=amd_fidelityfx_loader_dx12.dll
    if [[ -f $bin/fsr/$fsr_loader ]]; then
        export LEOWENYA_FSR_PATH="$bin/fsr"
    elif [[ -n $game_dir && -f $game_dir/bin/fsr/$fsr_loader ]]; then
        export LEOWENYA_FSR_PATH="$game_dir/bin/fsr"
    fi
fi
# Explicit optional runtime folders, bindings and logs use Windows paths
# inside the CLI. Keep already translated Windows overrides intact.
extra_paths=()
for key in LEOWENYA_FSR_PATH LEOWENYA_DLSS_PATH LEOWENYA_DLSS_INT8_DIR LEOWENYA_STREAMLINE_DIR LEOWENYA_XESS_PATH LEOWENYA_SDL_PATH LEOWENYA_MODS_DIR LEOWENYA_MNK_BINDINGS LEOWENYA_MFG_UNLOCKER LEOWENYA_LOG_FILE; do
    value=${!key:-}
    [[ -n $value ]] || continue
    [[ $value != *$'\n'* && $value != *$'\r'* ]] || die "Invalid path for $key"
    case $value in
        [a-zA-Z]:[\\/]*|\\\\*) continue ;;
        /*) ;;
        *) die "Use an absolute Linux or Windows path for $key." ;;
    esac
    path=$(linux_path "$value")
    if [[ $key == LEOWENYA_MNK_BINDINGS || $key == LEOWENYA_MFG_UNLOCKER || $key == LEOWENYA_LOG_FILE ]]; then
        extra_paths+=("$(dirname -- "$path")")
    else
        extra_paths+=("$path")
    fi
    mapped=$(wine_path "$path")
    export "$key=$mapped"
done
export VKD3D_CONFIG=${VKD3D_CONFIG-pipeline_library_app_cache}
if [[ $runner == proton ]]; then
    # MFG-Unlocker under Proton needs nvcuda exposed so Streamline's DLSS-G
    # wrapper can be patched (#3059). Respect an explicit override (including 0).
    if [[ -n ${LEOWENYA_MFG_UNLOCKER:-} && ${LEOWENYA_MFG_UNLOCKER} != 0 && ! -v PROTON_NVIDIA_NVCUDA ]]; then
        export PROTON_NVIDIA_NVCUDA=1
    fi
    export STEAM_COMPAT_INSTALL_PATH=${STEAM_COMPAT_INSTALL_PATH:-$bin}
    expose_paths "$bin" "$shaders" "$data" "$cache" "$WINEPREFIX" "${extra_paths[@]}"
    if [[ -n $game_dir ]]; then expose_paths "$game_dir"; fi
else
    export WINEDLLOVERRIDES="${WINEDLLOVERRIDES:+$WINEDLLOVERRIDES;}d3d12,d3d12core,dxgi=n"
fi
export WINEDLLOVERRIDES="${WINEDLLOVERRIDES:+$WINEDLLOVERRIDES;}d3dcompiler_47=n"
# Pass a Windows path to avoid GE-Proton routing the CLI via a GUI shim
# which loses stdout and the process exit status.
cmd=("$command_path" "$(wine_path "$bin/leowenya.exe")" "${args[@]}")
if ((print_env)); then
    printf 'Runner=%s\nWINEPREFIX=%s\nLEOWENYA_DATA_DIR=%s\nLEOWENYA_CACHE_DIR=%s\nLEOWENYA_SHADER_REPLACE=%s\n' \
        "$runner" "$WINEPREFIX" "$LEOWENYA_DATA_DIR" "$LEOWENYA_CACHE_DIR" "$LEOWENYA_SHADER_REPLACE"
    if [[ $runner == proton ]]; then printf 'PROTONPATH=%s\n' "$PROTONPATH"; fi
    if [[ -n ${PROTON_NVIDIA_NVCUDA:-} ]]; then printf 'PROTON_NVIDIA_NVCUDA=%s\n' "$PROTON_NVIDIA_NVCUDA"; fi
    if [[ -n ${LEOWENYA_LOG_FILE:-} ]]; then printf 'LEOWENYA_LOG_FILE=%s\n' "$LEOWENYA_LOG_FILE"; fi
    if [[ -n ${LEOWENYA_FSR_PATH:-} ]]; then printf 'LEOWENYA_FSR_PATH=%s\n' "$LEOWENYA_FSR_PATH"; fi
    printf '%q ' "${cmd[@]}"
    printf '\n'
    exit 0
fi
mkdir -p -- "$data" "$cache" "$WINEPREFIX"
cd -- "$data"
exec "${cmd[@]}"
