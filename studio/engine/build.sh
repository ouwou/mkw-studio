#!/bin/sh
# Builds engine.bin, which the studio puts into every distribution. Needs: rustup target add powerpc-unknown-linux-gnu
cd "$(dirname "$0")" && R="$(rustc --print sysroot)/lib/rustlib" && B="$R/x86_64-pc-windows-msvc/bin" && mkdir -p out || exit 1
for G in E P J; do
rustc --edition 2024 --cfg "region=\"$G\"" --target powerpc-unknown-linux-gnu -C opt-level=s -C panic=abort -C relocation-model=static -C target-cpu=750 -C overflow-checks=off --crate-type lib --emit=obj main.rs -o out/engine.o || exit 1
# Rust's own checks would bring in 60 KB of message code; they all lead to stop() instead
D=$(python -c "
from elftools.elf.elffile import ELFFile
t=ELFFile(open('out/engine.o','rb')).get_section_by_name('.symtab')
print(' '.join('--defsym='+x.name+'=stop' for x in t.iter_symbols() if x['st_shndx']=='SHN_UNDEF' and 'panic' in x.name))")
"$B/rust-lld" -flavor gnu -m elf32ppc -T link.ld --gc-sections -e start $D out/engine.o "$R"/powerpc-unknown-linux-gnu/lib/libcore-*.rlib "$R"/powerpc-unknown-linux-gnu/lib/libcompiler_builtins-*.rlib -o out/engine.elf && "$B/rust-objcopy" -O binary out/engine.elf ../crates/app/engine-$G.bin || exit 1
done
ls -l ../crates/app/engine-*.bin
