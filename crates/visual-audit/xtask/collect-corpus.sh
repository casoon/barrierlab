#!/bin/sh
# SPDX-FileCopyrightText: 2026 CASOON
# SPDX-License-Identifier: MIT
#
# Rendert alle Fälle in tests/corpus neu (Screenshot + Boxen). Nötig nur, wenn
# ein Fall oder der Sammler sich ändert; die Ergebnisse sind eingecheckt.
set -eu
cd "$(dirname "$0")/.."
out=tests/corpus
run() { # <fall> <viewports> [dpr]
  node xtask/collect.mjs "$out/$1.html" --out "$out" --name "$1" --viewport "$2" --dpr "${3:-1}"
}
for c in overlap_card_title_price overlap_ok clipped_badge clipped_ok \
  fixed_header_covers_links fixed_behind_nav fixed_header_ok blank_white_screen \
  blank_plain_page image_flat_placeholder image_ok clipped_tile_title clipped_tile_ok \
  regression_card regression_card_changed regression_card_same; do
  run "$c" 320x640
done
for c in reflow_fixed_width reflow_ok reflow_table; do run "$c" 320x640,1280x800; done
run fixed_header_ok 1280x800
run clipped_tile_title 320x640 2
