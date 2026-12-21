#!/usr/bin/env bash
# Build once, then run every core test binary in parallel. Exit code is non-zero if any fails.
cargo test -p mediabot-core --no-run --message-format=json 2>target/test-build.log | python -c "
import sys,json
for l in sys.stdin:
    m=json.loads(l)
    if m.get('executable') and m.get('profile',{}).get('test'): print(m['executable'].replace(chr(92),'/'))" | tr -d "\r" > target/test-bins.txt
[ -s target/test-bins.txt ] || { grep -E -A7 '^error' target/test-build.log | head -${LINES_MAX:-80}; exit 1; }
rc=0; pids=(); i=0
while read -r b; do ( "$b" --nocapture > "target/test-out-$i.log" 2>&1 ) & pids+=($!); i=$((i+1)); done < target/test-bins.txt
for p in "${pids[@]}"; do wait "$p" || rc=1; done
grep -hE '^(test result|scan|plan|rename|undo |10000)|FAILED|panicked|left:|right:' target/test-out-*.log
exit $rc
