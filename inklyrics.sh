#!/bin/sh

SCRIPT_DIR="$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)"
if [ "${SCRIPT_DIR}" != "/tmp" ]; then
    cp -pf "$0" "/tmp/inklyrics.sh"
    chmod 755 "/tmp/inklyrics.sh"
    exec "/tmp/inklyrics.sh" "$@"
fi

APP_DIR="/mnt/onboard/.adds/alpine"
BIN="${APP_DIR}/inklyrics"
PID_FILE="/tmp/inklyrics.pid"
FBINK=""
for cand in "/mnt/onboard/.adds/alpine/fbink" "/mnt/onboard/.adds/koreader/fbink" "/usr/bin/fbink" "/usr/local/bin/fbink"; do
    if [ -x "${cand}" ]; then
        FBINK="${cand}"
        break
    fi
done
if [ -z "${FBINK}" ] && command -v fbink >/dev/null 2>&1; then
    FBINK="$(command -v fbink)"
fi

FONT_CJK=""
for fcand in \
    "/mnt/onboard/.adds/alpine/fonts/NotoSansCJKsc-Regular.otf" \
    "/mnt/onboard/.adds/koreader/fonts/noto/NotoSansCJKsc-Regular.otf" \
    "/mnt/onboard/fonts/NotoSansCJKsc-Regular.otf" \
    "/usr/local/Kobo/fonts/NotoSansCJK-Regular.ttc"; do
    if [ -f "${fcand}" ]; then
        FONT_CJK="${fcand}"
        break
    fi
done

if [ -f "${PID_FILE}" ] && kill -0 "$(cat "${PID_FILE}" 2>/dev/null)" 2>/dev/null; then
    exit 0
fi
echo $$ > "${PID_FILE}"

# Siphon Nickel's runtime environment before stopping it
if pkill -0 nickel; then
    NPID="$(pidof -s nickel)"
    if [ -n "${NPID}" ] && [ -r "/proc/${NPID}/environ" ]; then
        eval "$(tr '\0' '\n' < "/proc/${NPID}/environ" | grep -E '^(DBUS_SESSION_BUS_ADDRESS|NICKEL_HOME|WIFI_MODULE|LANG|INTERFACE|PLATFORM|PRODUCT)=' | sed "s/'/'\\\\''/g; s/=\(.*\)/='\1'/; s/^/export /")"
    fi
    sync
    killall -q -TERM nickel hindenburg sickel fickel strickel fontickel adobehost foxitpdf iink dhcpcd-dbus QtWebEngineProcess
    i=0
    while pkill -0 nickel && [ $i -lt 25 ]; do
        usleep 100000
        i=$((i + 1))
    done
    rm -f /tmp/nickel-hardware-status
fi

export NICKEL_HOME="${NICKEL_HOME:-/mnt/onboard/.kobo}"
export INTERFACE="${INTERFACE:-eth0}"
export WIFI_MODULE="${WIFI_MODULE:-8189fs}"
export PLATFORM="${PLATFORM:-mx6ull-ntx}"
if [ -z "${PRODUCT}" ] && [ -x /bin/kobo_config.sh ]; then
    PRODUCT="$(/bin/kobo_config.sh 2>/dev/null)"
fi
export PRODUCT="${PRODUCT:-luna}"
export LANG="${LANG:-en_US.UTF-8}"
export PATH="/sbin:/bin:/usr/sbin:/usr/bin:/usr/lib:"
if [ -z "${DBUS_SESSION_BUS_ADDRESS}" ]; then
    DBUS_SOCK="$(ls -1t /tmp/dbus-* 2>/dev/null | head -n 1)"
    if [ -n "${DBUS_SOCK}" ]; then
        export DBUS_SESSION_BUS_ADDRESS="unix:path=${DBUS_SOCK}"
    else
        DBUS_SESSION_BUS_ADDRESS="$(/bin/dbus-daemon --session --print-address --fork)"
        export DBUS_SESSION_BUS_ADDRESS
    fi
fi

cp -pf "${BIN}" /tmp/inklyrics
chmod 755 /tmp/inklyrics

/tmp/inklyrics

if [ -x "${FBINK}" ]; then
    if [ -n "${FONT_CJK}" ] && [ -f "${FONT_CJK}" ]; then
        "${FBINK}" -q -c -pmM -W DU -t "regular=${FONT_CJK},size=16" "正在返回阅读..."
    else
        "${FBINK}" -q -c -pmM -W DU "Returning to Kobo..."
    fi
fi
rm -f /tmp/inklyrics "${PID_FILE}"

if grep -q "^${WIFI_MODULE} " "/proc/modules"; then
    killall -q -TERM restore-wifi-async.sh enable-wifi.sh obtain-ip.sh 2>/dev/null || true
    if [ -x "/sbin/dhcpcd" ]; then
        dhcpcd -d -k "${INTERFACE}" 2>/dev/null || true
    fi
    killall -q -TERM udhcpc default.script dhcpcd 2>/dev/null || true
    wpa_cli -i "${INTERFACE}" terminate 2>/dev/null || true
    killall -q -TERM wpa_supplicant 2>/dev/null || true
    ifconfig "${INTERFACE}" down 2>/dev/null || true
    usleep 200000
    rmmod "${WIFI_MODULE}" 2>/dev/null || true
    if grep -q "^sdio_wifi_pwr " "/proc/modules"; then
        usleep 200000
        rmmod sdio_wifi_pwr 2>/dev/null || true
    fi
fi

if ! pkill -0 koreader; then
    if [ -e "/etc/init.d/on-animator.sh" ]; then
        (usleep 200000; /etc/init.d/on-animator.sh) &
    fi
    rm -f /tmp/nickel-hardware-status
    mkfifo /tmp/nickel-hardware-status
    sync
    export LD_LIBRARY_PATH="/usr/local/Kobo"
    export QT_GSTREAMER_PLAYBIN_AUDIOSINK="alsasink"
    export QT_GSTREAMER_PLAYBIN_AUDIOSINK_DEVICE_PARAMETER="bluealsa:DEV=00:00:00:00:00:00"
    export LIBC_FATAL_STDERR_=1
    cd /
    /usr/local/Kobo/hindenburg &
    /usr/local/Kobo/nickel -platform kobo -skipFontLoad &
    udevadm trigger &
fi

exit 0
