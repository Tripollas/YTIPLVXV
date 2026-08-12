#!/bin/bash
# Mantiene el dev server vivo
cd /home/z/my-project
while true; do
  echo "[$(date)] Iniciando dev server..."
  bun run dev > /tmp/dev.log 2>&1
  echo "[$(date)] Dev server murió, reiniciando en 2s..."
  sleep 2
done
