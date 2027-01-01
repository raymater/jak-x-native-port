# clean.sh section: nothing about this computer (folder names) in a program made for others; to be read with ".", then cargo … "${clean[@]}"
clean=(--config "$1.rustflags=[\"--remap-path-prefix=$PWD=jakx\",\"--remap-path-prefix=$(rustc --print sysroot)=rust\",\"--remap-path-prefix=$HOME=home\"]")
