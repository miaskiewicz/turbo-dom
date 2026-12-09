#!/bin/sh
# Opt-in LLVM branch instrumentation for coverage test builds.
compiler="$1"
shift
case " $* " in
  *' --test '*|*' --crate-name turbo_dom '*|*' --crate-name turbo_dom_parser '*|*' --crate-name turbo_dom_layout '*) exec "$compiler" "$@" -C instrument-coverage -Z coverage-options=branch ;;
  *) exec "$compiler" "$@" ;;
esac
