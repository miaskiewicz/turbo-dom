#!/bin/sh
# Test-only LLVM branch instrumentation for parity-coverage.sh.
compiler="$1"
shift
case " $* " in
  *' --test '*) exec "$compiler" "$@" -C instrument-coverage -Z coverage-options=branch ;;
  *) exec "$compiler" "$@" ;;
esac
