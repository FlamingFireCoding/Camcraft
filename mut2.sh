#!/bin/bash
F=assets/posts/heidenhain-klartext.cps
cp $F /tmp/orig.cps
python3 - <<'PY'
p='assets/posts/heidenhain-klartext.cps'
s=open(p).read()
a=' && (dialect.drillC200 === "q211" || dialect.drillC200 === "q395");'
assert a in s
open(p,'w').write(s.replace(a,';',1))
PY
echo "=== MUTATION: onePlunge without the cycle 200 level clause"
cargo test -p camcraft-post --test script_goldens plate_review 2>&1 | grep -E "^test .*FAILED|test result"
cp /tmp/orig.cps $F
echo "=== CLEAN"
cargo test -p camcraft-post --test script_goldens plate_review 2>&1 | grep -E "^test .*FAILED|test result"
