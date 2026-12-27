#!/bin/sh
# SPDX-FileCopyrightText: 2026 The Open Kannada Authors
# SPDX-License-Identifier: MIT OR Apache-2.0
# Checks the committed dictionary with the real Hunspell: known words pass, misspellings fail and get the right suggestion.
set -eu
# Usage: hunspell-smoke.sh [dictionary] [core|government]. With "core", skip names and loanwords that Alar
# lacks; with "government", also check words of government writing.
dict="${1:-dict/kn_IN}"
good="ಮರಗಳಲ್ಲಿ ಮನೆಯಲ್ಲಿದೆ ಮಾಡಲಾಗಿದೆ ಮಾಡಿದ್ದಾರೆ ಬಂದರು ಹೋಯಿತು ಎಂಬುದನ್ನು ಅವರಿಗೆ ವಸ್ತುವಿನ ಕಾಡಿನಲ್ಲಿ ತಹಶೀಲ್ದಾರ್ ತಹಸೀಲ್ದಾರ್ ಮಾನ್ಯರೇ ಶಾಸನವೊಂದರಿಂದ ವ್ಯತ್ಯಾಸವೇನೂ ಸಂಬಂಧವಿರುವುದನ್ನು ಇಲ್ಲದೆಯೂ ಹಾಗೇ ಎನಿಸುವುದಿಲ್ಲ ಉಳಿದವಕ್ಕಿಂತ ಹಾನಿಯನ್ನುಂಟುಮಾಡದೆ"
if [ "${2:-}" != "core" ]; then
  good="$good ಬೆಂಗಳೂರಿನಲ್ಲಿ ಬ್ಯಾಂಕ್‌ನಲ್ಲಿ ಆಧುನಿಕತಾವಾದದ"
fi
if [ "${2:-}" = "government" ]; then
  good="$good ಗ್ರಾಮಪಂಚಾಯಿತಿಯಲ್ಲಿ ಶಿಕ್ಷಣಾಧಿಕಾರಿಗಳು"
fi
bad="ಮರನನ್ನು ಮನೆವನ್ನು ವಿರುದ್ದ ನಿರ್ಧಿಷ್ಟ ಹಾಗು ಬರಿದರು ಅಭಿವೃದ್ದಿ ನಿಗಧಿಪಡಿಸಿರುವ ಅಪೌಷ್ಠಿಕ ವೈದ್ಯಪದ್ದತಿ ಪ್ರೊಕ್ಯೂರಮೆಂಟ ಮಾನ್ಯರೆ ಮಧ್ಯೂ"
# Pieces of ಸಿನಿಮಾದ, ರಷ್ಯಾದ and ಚೀನಾದ read as a noun joined to ಆದ.
bad="$bad ಸಿನಿಮು ರಷ್ಯು ಚೀನು"
rejected=$(printf '%s\n' $good $bad | hunspell -d "$dict" -l)
status=0
for w in $good; do
  if printf '%s\n' "$rejected" | grep -qx "$w"; then echo "rejected a correct word: $w"; status=1; fi
done
for w in $bad; do
  if ! printf '%s\n' "$rejected" | grep -qx "$w"; then echo "accepted a misspelling: $w"; status=1; fi
done
# A misspelling and the first suggestion it must get.
for pair in ಕ್ರುಷಿ:ಕೃಷಿ ದ್ರುಷ್ಟಿ:ದೃಷ್ಟಿ ಸ್ರುಷ್ಟಿ:ಸೃಷ್ಟಿ ಪ್ರುಥ್ವಿ:ಪೃಥ್ವಿ ತಹಶಿಲ್ದಾರ್:ತಹಶೀಲ್ದಾರ್ ತಹಸಿಲ್ದಾರ್:ತಹಶೀಲ್ದಾರ್; do
  miss="${pair%%:*}" want="${pair#*:}"
  got=$(printf '%s\n' "$miss" | hunspell -d "$dict" -a | sed -n 's/^& [^:]*: \([^,]*\).*/\1/p')
  if [ "$got" != "$want" ]; then echo "first suggestion for $miss is '$got', not $want"; status=1; fi
done
[ "$status" -eq 0 ] && echo "hunspell smoke test passed for $dict"
exit "$status"
