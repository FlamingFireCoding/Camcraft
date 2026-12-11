#!/bin/bash
cargo test -p camcraft-post --test script_goldens plate_review_tests::a_ 2>&1 | grep -v "^   Compiling" | tail -60
