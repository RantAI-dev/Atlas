#!/usr/bin/env bash
# Checks that the list of features is complete and that every spec is a piece of it. It exists because the first
# two lists left out features that every platform of this kind has, and the owner had to find them.
#
#   scripts/product-map.sh check     the numbers, areas and totals of docs/plan/product-map.md agree; every row of
#                                    docs/plan/coverage.tsv has a decision; every spec names its feature
#   scripts/product-map.sh list      number, area and name of every feature
#
# It cannot know a capability that is in no row of coverage.tsv.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
map="${PRODUCT_MAP:-docs/plan/product-map.md}"
cover="${PRODUCT_COVERAGE:-docs/plan/coverage.tsv}"
specs="${SPEC_DIR:-docs/specs}"

features() {  # number, area, name, stage
  awk -F' *[|] *' '/^## /{stage = ($2 == "" && match($0, /^## Stage [0-9]/)) ? substr($0, 10, 1) : ""}
    stage != "" && $2 ~ /^[0-9]+$/ {print $2 "\t" $4 "\t" $3 "\t" stage}' "$map"
}

case "${1:-}" in
  list) features | cut -f1-3 ;;
  check)
    fail=0; no() { echo "product-map: $*"; fail=1; }
    all="$(features)"
    [ -n "$all" ] || no "$map lists no feature"
    [ "$(cut -f1 <<<"$all")" = "$(seq "$(wc -l <<<"$all")")" ] || no "$map: the numbers must run from 1 without a gap or a repeat"

    # The table of areas counts what the stages below it list.
    while IFS=$'\t' read -r area s1 s2 s3; do
      n=1
      for want in "$s1" "$s2" "$s3"; do
        have="$(awk -F'\t' -v a="$area" -v s="$n" '(a == "Total" || $2 == a) && $4 == s' <<<"$all" | grep -c .)"
        [ "${want:-0}" = "$have" ] || no "$map: $area, stage $n says ${want:-0} and lists $have"
        n=$((n + 1))
      done
    done < <(awk -F' *[|] *' '/^## /{on = ($0 == "## The areas")} on && NF > 5 && $2 !~ /^(Area|-+)$/ {
      gsub(/[*]/, ""); printf "%s\t%s\t%s\t%s\n", $2, $4 == "" ? 0 : $4, $5 == "" ? 0 : $5, $6 == "" ? 0 : $6}' "$map")
    while IFS= read -r area; do
      grep -qF "| $area |" <(sed -n '/^## The areas/,/^## Stage 1/p' "$map") || no "$map: the area \"$area\" is not in the table of areas"
    done < <(cut -f2 <<<"$all" | sort -u)

    used=" "
    while IFS=$'\t' read -r what where why; do
      case "$what" in ''|'#'*) continue ;; esac
      case "$where" in
        later|no) [ -n "$why" ] || no "$cover: \"$what\" is \"$where\" without a reason" ;;
        *[!0-9]*|'') no "$cover: \"$what\" has no decision: a feature number, later or no" ;;
        *) cut -f1 <<<"$all" | grep -qx "$where" || no "$cover: \"$what\" points to feature $where, which is not on the map"
           used="$used$where " ;;
      esac
    done <"$cover"
    while IFS= read -r n; do
      case "$used" in *" $n "*) ;; *) no "$cover: no capability belongs to feature $n" ;; esac
    done < <(cut -f1 <<<"$all")

    for f in "$specs"/*.md; do
      [ -f "$f" ] && [ "$(basename "$f")" != README.md ] || continue
      n="$(sed -nE 's/^Product map: ([0-9]+)$/\1/p' "$f" | head -1)"
      if [ -z "$n" ]; then no "$f: say which feature it is, in a line \"Product map: <number>\""
      else cut -f1 <<<"$all" | grep -qx "$n" || no "$f: feature $n is not on the map"; fi
    done
    [ "$fail" -eq 0 ] && echo "product-map: ok ($(wc -l <<<"$all") features)"
    exit "$fail" ;;
  *) sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac
