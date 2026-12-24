#!/usr/bin/env bash
# Abre Weddell Studio en su ventana.
cd "$(dirname "$0")" || exit 1
exec .venv/bin/python WeddellStudio.pyw
