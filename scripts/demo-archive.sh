#!/bin/bash
# Archive la démo dans target/EvoliDemo.zip, à joindre à une release GitHub.
set -euo pipefail
cd "$(dirname "$0")/.."
bash scripts/bundle.sh --demo
ditto -c -k --norsrc --keepParent target/EvoliDemo.app target/EvoliDemo.zip
unzip -tq target/EvoliDemo.zip
