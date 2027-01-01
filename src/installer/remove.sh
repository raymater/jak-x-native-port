#!/bin/bash
# Uninstalls Jak X, once confirmed. Saves and settings are kept.
here=$(dirname "$(readlink -f "$0")"); cd / || exit 1
exec "$here/ps2rt" desinstaller "$here"
