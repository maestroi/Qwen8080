#!/bin/sh
# m08-fixed.sh — the corrected M8 one-line-error check, re-filed by the loop
# as a regression item (check: `sh checks/m08-fixed.sh`). This file was
# deleted 2026-12-13 when the corrected check was folded into checks/m08.sh
# (DIRECTION ruling); this wrapper keeps the re-filed command green by
# exec'ing the canonical check, so the assertions cannot drift from m08.sh.
# The check is unchanged and honest: a deliberately bad source line must give
# exactly one error line naming the file, the real line and the problem;
# exit 1; never a panic (ACCEPTANCE.md M8). Negative probe: a valid source
# produces no one-line error, so the same assertions fail on it (seen red
# this session via checks/.m08-probe.sh, deleted before commit).
exec sh "$(dirname "$0")/m08.sh"
