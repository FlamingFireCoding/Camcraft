#!/bin/bash
# throwaway: mutate the post one arm at a time, run the new pins, report which go red
F=assets/posts/heidenhain-klartext.cps
cp $F /tmp/orig.cps
run() { cp /tmp/orig.cps $F; python3 - "$1" "$2" <<'PY'
import sys
p='assets/posts/heidenhain-klartext.cps'
s=open(p).read()
a,b=sys.argv[1],sys.argv[2]
assert a in s, a
open(p,'w').write(s.replace(a,b,1))
PY
echo "=== MUTATION: $1 -> $2"; cargo test -p camcraft-post --test script_goldens plate_review 2>&1 | grep -E "^test .*FAILED|test result"; }
run 'p.Q >= travel - CYCLE_TOL' 'p.Q >= travel'
run 'p.Q >= travel - CYCLE_TOL' 'p.Q >= travel - 2'
run 'hop === null ? clearance : hop - entry' 'clearance'
run 'running.flood === flood' 'true'
run '  if (!inSection) stopSpindle();' ''
run 'if (!inSection) stopSpindle();' 'stopSpindle();'
run ' && (dialect.drillC200 === "q211" || dialect.drillC200 === "q395");' ';'
cp /tmp/orig.cps $F
echo "=== CLEAN"; cargo test -p camcraft-post --test script_goldens plate_review 2>&1 | grep -E "^test .*FAILED|panicked|left|right|test result"
