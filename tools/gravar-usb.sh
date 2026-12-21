#!/bin/sh
# Atalho antigo: hoje o pendrive e uma particao unica FAT32, preparada pelo install.sh.
exec "$(dirname "$0")/../install.sh" "$@"
