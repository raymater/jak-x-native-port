#!/bin/bash
# Starts Jak X. The settings are in the game (Options) and in ~/.config/ps2rt/jakx.conf
cd "$(dirname "$(readlink -f "$0")")" || exit 1
unset VK_INSTANCE_LAYERS # driver layers meant for the desktop, of no use here
# In a Debian container, the system's Vulkan manifest names a folder that does not exist there.
if [ -e /usr/lib/x86_64-linux-gnu/libGLX_nvidia.so.0 ] && [ ! -e /usr/lib64/libGLX_nvidia.so.0 ] && [ -z "$VK_ICD_FILENAMES" ]; then export VK_ICD_FILENAMES="$PWD/config/nvidia_icd.debian.json"; fi
exec ./ps2rt JAKX.iso
