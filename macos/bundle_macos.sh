#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

BIN_PATH="${1:-${INKLYRICS_BIN:-${REPO_ROOT}/outputs/inklyrics-pc}}"
FRAMEWORK_PATH="${2:-${MEDIAREMOTE_FRAMEWORK:-}}"
PL_PATH="${3:-${MEDIAREMOTE_PL:-}}"
OUT_DIR="${4:-${OUT_DIR:-${REPO_ROOT}/outputs}}"
SIGN_IDENTITY="${APPLE_SIGN_IDENTITY:--}"

if [[ ! -f "${BIN_PATH}" ]]; then
    echo "Error: binary not found at ${BIN_PATH}" >&2
    exit 1
fi
if [[ -z "${FRAMEWORK_PATH}" || ! -d "${FRAMEWORK_PATH}" ]]; then
    echo "Error: MediaRemoteAdapter.framework not found at '${FRAMEWORK_PATH}'" >&2
    exit 1
fi
if [[ -z "${PL_PATH}" || ! -f "${PL_PATH}" ]]; then
    echo "Error: mediaremote-adapter.pl not found at '${PL_PATH}'" >&2
    exit 1
fi

mkdir -p "${OUT_DIR}"
APP_DIR="${OUT_DIR}/InkLyrics.app"
DMG_PATH="${OUT_DIR}/InkLyrics-macOS-universal.dmg"

rm -rf "${APP_DIR}" "${DMG_PATH}"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

cp -f "${SCRIPT_DIR}/Info.plist" "${APP_DIR}/Contents/Info.plist"
cp -f "${BIN_PATH}" "${APP_DIR}/Contents/MacOS/inklyrics-pc"
chmod 755 "${APP_DIR}/Contents/MacOS/inklyrics-pc"

ditto "${FRAMEWORK_PATH}" "${APP_DIR}/Contents/Resources/MediaRemoteAdapter.framework"
cp -f "${PL_PATH}" "${APP_DIR}/Contents/Resources/mediaremote-adapter.pl"
chmod 755 "${APP_DIR}/Contents/Resources/mediaremote-adapter.pl"

LOGO_PNG="${REPO_ROOT}/assets/logo.png"
if [[ -f "${LOGO_PNG}" ]] && command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
    ICONSET_DIR="$(mktemp -d)/AppIcon.iconset"
    mkdir -p "${ICONSET_DIR}"
    sips -z 16 16     "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_16x16.png" >/dev/null
    sips -z 32 32     "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_16x16@2x.png" >/dev/null
    sips -z 32 32     "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_32x32.png" >/dev/null
    sips -z 64 64     "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_32x32@2x.png" >/dev/null
    sips -z 128 128   "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_128x128.png" >/dev/null
    sips -z 256 256   "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_128x128@2x.png" >/dev/null
    sips -z 256 256   "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_256x256.png" >/dev/null
    sips -z 512 512   "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_256x256@2x.png" >/dev/null
    sips -z 512 512   "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_512x512.png" >/dev/null
    sips -z 1024 1024 "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_512x512@2x.png" >/dev/null
    iconutil -c icns "${ICONSET_DIR}" -o "${APP_DIR}/Contents/Resources/AppIcon.icns"
    rm -rf "$(dirname "${ICONSET_DIR}")"
fi

if [[ "${SIGN_IDENTITY}" == "-" ]]; then
    codesign --force --deep --sign - "${APP_DIR}"
else
    codesign --force --deep --options runtime --timestamp --sign "${SIGN_IDENTITY}" "${APP_DIR}"
fi
codesign --verify --deep --strict "${APP_DIR}"

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "${STAGE_DIR}"' EXIT
ditto "${APP_DIR}" "${STAGE_DIR}/InkLyrics.app"
ln -s /Applications "${STAGE_DIR}/Applications"

for attempt in 1 2 3; do
    if hdiutil create \
        -volname "InkLyrics" \
        -srcfolder "${STAGE_DIR}" \
        -ov -format UDZO \
        "${DMG_PATH}"; then
        break
    fi
    if [[ "${attempt}" -eq 3 ]]; then
        echo "Error: hdiutil create failed after 3 attempts" >&2
        exit 1
    fi
    sleep 3
done

echo "Built bundle: ${APP_DIR}"
echo "Built DMG:    ${DMG_PATH}"
