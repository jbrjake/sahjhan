#!/bin/zsh
# usage: event-forgery-repro.sh <binary> <fresh dir> <sahjhan checkout>
# sj-s59swp6: the engine's own records written with `sahjhan event`, on
# examples/minimal. First the state, then the config seal.
B=$1; D=$2; R=$3
fresh() { rm -rf $D && mkdir -p $D && cp -R $R/examples/minimal $D/cfg && cd $D && git init -q . && $B --config-dir cfg init > /dev/null; }
r() { echo "\$ sahjhan $*" | cut -c1-90; $B --config-dir cfg "$@" 2>&1 | cut -c1-170; echo "  exit ${pipestatus[1]}"; }
$B --version
echo "--- the state"; fresh
r event state_transition --field from=idle --field to=done --field command=complete
r status --no-gates
echo "--- the seal: record the hashes of an edit, then make it"; fresh
awk '/^gates = \[$/ {print "gates = []"; skip=1; next} skip && /^\]$/ {skip=0; next} !skip {print}' cfg/transitions.toml > gutted.toml
F=()
for k in protocol states transitions events renders hooks trusted_callers vault; do
  f=cfg/${k/_/-}.toml; [ $k = transitions ] && f=gutted.toml
  if [ -f $f ]; then h=$(shasum -a 256 $f | cut -d' ' -f1); else h=$(printf '' | shasum -a 256 | cut -d' ' -f1); fi
  F+=(--field config_seal_$k=$h)
done
r event config_reseal $F
cp gutted.toml cfg/transitions.toml
r transition begin
r transition complete
