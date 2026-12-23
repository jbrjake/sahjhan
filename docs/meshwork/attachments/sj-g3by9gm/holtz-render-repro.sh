#!/bin/zsh
# usage: holtz-render-repro.sh <binary> <fresh dir> <holtz checkout>
# holtz#ho-1xz2eb6: holtz's config as of f5d1d72, then with the one entry on a
# trigger the engine has.
B=$1; D=$2; H=$3
rm -rf $D && mkdir -p $D && git -C $H archive f5d1d72 enforcement | tar -x -C $D && cd $D && git init -q .
$B --version
echo '$ sahjhan validate   # f5d1d72 as committed'
$B --config-dir enforcement validate; echo "  exit $?"
sed -i '' -e 's/^trigger = "on_state"$/trigger = "on_transition"/' -e '/^state = "converged"$/d' enforcement/renders.toml
echo '$ sahjhan validate   # SUMMARY.md on on_transition, `state` dropped'
$B --config-dir enforcement validate; echo "  exit $?"
