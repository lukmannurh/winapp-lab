#!/bin/sh
# One-command setup for Windows App Lab: ./setup.sh
# Bootstraps Python 3 if needed, then hands over to setup.py, which
# installs missing system tools, downloads the pinned portable Wine
# build with SHA-256 verification, creates the isolated prefix, and
# runs the doctor checks. No large binary is stored in the repository.
set -eu
cd "$(dirname "$0")"

if ! command -v python3 >/dev/null 2>&1; then
    echo "[bootstrap] python3 missing, installing it first"
    SUDO=""
    if [ "$(id -u)" -ne 0 ]; then
        command -v sudo >/dev/null 2>&1 && SUDO="sudo" || {
            echo "root or sudo is required to install python3" >&2; exit 1; }
    fi
    if command -v apt-get >/dev/null 2>&1; then
        $SUDO apt-get update -qq
        DEBIAN_FRONTEND=noninteractive $SUDO apt-get install -y -qq \
            --no-install-recommends python3 ca-certificates
    elif command -v dnf >/dev/null 2>&1; then
        $SUDO dnf install -y python3 ca-certificates
    elif command -v pacman >/dev/null 2>&1; then
        $SUDO pacman -Sy --noconfirm --needed python ca-certificates
    elif command -v apk >/dev/null 2>&1; then
        $SUDO apk add --no-cache python3 ca-certificates
    elif command -v zypper >/dev/null 2>&1; then
        $SUDO zypper --non-interactive install --no-recommends \
            python3 ca-certificates
    else
        echo "no supported package manager; install python3 manually" >&2
        exit 1
    fi
fi

exec python3 setup.py "$@"
