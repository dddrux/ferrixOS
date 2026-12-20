#!/bin/sh
# registra o crate no workspace e cria `make j2me-test` (idempotente)
cd "$(dirname "$0")/../.." || exit 1
grep -q '"pkg/j2me"' Cargo.toml || sed -i 's|"pkg/f3d"\]|"pkg/f3d", "pkg/j2me"]|' Cargo.toml
grep -q '^j2me-test:' Makefile || printf '\n.PHONY: j2me-test\nj2me-test:\n\tcargo test -q -p j2me\n' >> Makefile
grep -c j2me Cargo.toml Makefile
