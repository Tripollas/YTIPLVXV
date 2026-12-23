#!/usr/bin/env bash
# FUN FUN v0.1 — verificación estática rápida (no sustituye a cargo/gradle).
set -uo pipefail
cd "$(dirname "$0")/.."
FAIL=0

echo "== YAML =="
python3 - <<'EOF' || FAIL=1
import sys
try:
    import yaml
except ImportError:
    print("  (pyyaml no disponible; se omite esta comprobación)")
    sys.exit(0)
for f in [".github/workflows/ci.yml", "render.yaml"]:
    yaml.safe_load(open(f))
    print(f"  OK {f}")
EOF

echo "== Balance de llaves Rust/Kotlin (heurística) =="
python3 - <<'EOF' || FAIL=1
import glob, sys
bad = []
for pattern in ["server/src/**/*.rs", "server/tests/**/*.rs", "android/**/*.kt"]:
    for f in glob.glob(pattern, recursive=True):
        s = open(f, encoding="utf-8").read()
        if s.count("{") != s.count("}"):
            bad.append((f, "llaves", s.count("{"), s.count("}")))
        if s.count("(") != s.count(")"):
            bad.append((f, "parentesis", s.count("("), s.count(")")))
for f, kind, o, c in bad:
    print(f"  DESBALANCE {f} ({kind}): {o} vs {c}")
sys.exit(1 if bad else 0)
EOF

echo "== Migraciones y documentación =="
for f in database/migrations/0001_users_sessions.sql database/migrations/0002_posts_comments_votes.sql database/migrations/0003_moderation_idempotency.sql protocol/fun.proto docs/SECURITY.md docs/API.md docs/PROGRESS.md README.md .env.example render.yaml .github/workflows/ci.yml server/Dockerfile; do
  [ -f "$f" ] && echo "  OK $f" || { echo "  FALTA $f"; FAIL=1; }
done

echo "== Coherencia de mensajes proto =="
python3 - <<'EOF' || FAIL=1
import re, sys
proto = open("protocol/fun.proto", encoding="utf-8").read()
declared = set(re.findall(r"^message (\w+)", proto, re.M)) | set(re.findall(r"^enum (\w+)", proto, re.M))
import glob
used = set()
for f in glob.glob("server/src/**/*.rs", recursive=True):
    used |= set(re.findall(r"decode::<(\w+)>", open(f, encoding="utf-8").read()))
for f in glob.glob("server/tests/*.rs", recursive=True):
    used |= set(re.findall(r"decode::<(\w+)>", open(f, encoding="utf-8").read()))
used |= set(re.findall(r"\b(\w+)\.newBuilder\(\)", open("android/app/src/main/kotlin/com/funfun/app/data/FunApi.kt", encoding="utf-8").read()))
used |= set(re.findall(r"pb::<(\w+)>", open("server/tests/api.rs", encoding="utf-8").read()))
missing = sorted(u for u in used if len(u) > 2 and u not in declared)
if missing:
    print("  FALTAN en fun.proto:", missing)
    sys.exit(1)
print("  OK — todos los mensajes usados existen en fun.proto")
EOF

if [ "$FAIL" = "0" ]; then echo "== TODO OK =="; else echo "== HAY ERRORES =="; exit 1; fi
