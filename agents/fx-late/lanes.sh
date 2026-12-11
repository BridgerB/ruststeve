#!/bin/bash
# lanes.sh <run id> <dir> <lanes> <pattern...>: download each lane, delete the recordings, print ending/task and pattern counts
run=$1; dir=$2; n=$3; shift 3
mkdir -p "$dir"; cd "$dir" || exit 1
for i in $(seq 0 $((n-1))); do
  gh run download "$run" -R BridgerB/ruststeve -D lane-$i -n race-$run-lane-$i >/dev/null 2>&1
  find lane-$i -name '*.rsr' -delete
  d=$(ls lane-$i/*.ledger.txt 2>/dev/null | head -1); d=${d%.ledger.txt}
  line="$i $(sed -n 3,4p $d.case.txt | tr '\n' ' ' | cut -c1-90)"
  for p in "$@"; do line="$line | $p: $(grep -c "$p" $d.ledger.txt)"; done
  echo "$line"
done
