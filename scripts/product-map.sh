#!/usr/bin/env bash
# Checks that the list of features is complete and that every spec is a piece of it. It exists because the first
# two lists left out features that every platform of this kind has, and the owner had to find them.
#
#   scripts/product-map.sh check     the numbers, areas and totals of docs/plan/product-map.md agree; every row of
#                                    docs/plan/coverage.tsv has a decision; every spec names its feature; every other
#                                    feature has one brief in docs/briefs, with nothing left out
#   scripts/product-map.sh list      every feature: number, area, name, what is written about it, what it depends on, its stage,
#                                    what a user can do after it
#   scripts/product-map.sh decisions what the owner still has to decide in the briefs, with our recommendation
#
# It cannot know a capability that is in no row of coverage.tsv.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
map="${PRODUCT_MAP:-docs/plan/product-map.md}"
cover="${PRODUCT_COVERAGE:-docs/plan/coverage.tsv}"
specs="${SPEC_DIR:-docs/specs}"
briefs="${BRIEF_DIR:-docs/briefs}"

features() {  # number, area, name, stage, what a user can do after it
  awk -F' *[|] *' '/^## /{stage = ($2 == "" && match($0, /^## Stage [0-9]/)) ? substr($0, 10, 1) : ""}
    stage != "" && $2 ~ /^[0-9]+$/ {print $2 "\t" $4 "\t" $3 "\t" stage "\t" $5}' "$map"
}

about() {  # the files in folder $1 that say they are about feature $2
  grep -lxE "Product map: $2" "$1"/*.md 2>/dev/null | grep -v '/README\.md$'
}

brief_problems() {  # what is wrong with the brief $1 of feature $2, one line each
  awk -v n="$2" -v name="$3" '
    BEGIN {split("Problem|What it brings|Not in it|Screens|How it is built|Risks, and what to try first|Decisions", need, "|")}
    NR == 1 && $0 != "# Brief: " name {print "the first line must be \"# Brief: " name "\", as on the map"}
    /^Depends on: / {deps = 1; line = $0; sub(/^Depends on: /, "", line); k = split(line, on, /, */)
      for (i = 1; i <= k; i++) if (on[i] !~ /^[0-9]+$/ || on[i] + 0 < 1 || on[i] + 0 >= n + 0)
        print "depends on \"" on[i] "\": name features that are built before it, by number"}
    /^## / {part = substr($0, 4); seen[part]; next}
    part != "" && NF {filled[part]}
    part == "Decisions" && /^[|] *[0-9]/ {rows++; m = split($0, c, / *[|] */)
      if (m != 6) {print "decision " c[2] ": four columns, and no | in the text"; next}
      if (c[2] !~ ("^" n "[.][0-9]+$")) print "decision " c[2] ": the ids here are " n ".1, " n ".2 and so on"
      if (c[2] in ids) print "decision " c[2] " is there twice"; ids[c[2]]
      if (c[3] == "" || c[4] == "") print "decision " c[2] " needs a question and a recommendation"
      if (c[5] == "") print "decision " c[2] ": the answer is \"open\" until the owner gives one"}
    END {if (!deps) print "the line \"Depends on: <numbers>\" is missing"
      if (!rows) print "no decision is listed"
      for (i = 1; i in need; i++) if (!(need[i] in seen)) print "the part \"" need[i] "\" is missing"
        else if (!(need[i] in filled)) print "the part \"" need[i] "\" is empty"}' "$1"
}

case "${1:-}" in
  list)
    while IFS=$'\t' read -r n area name stage what; do
      f="$(about "$specs" "$n")"; state=spec
      [ -n "$f" ] || { f="$(about "$briefs" "$n")"; state=brief; }
      [ -n "$f" ] || state=nothing
      printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$n" "$area" "$name" "$state" "$(sed -n 's/^Depends on: //p' ${f:+"$f"} </dev/null)" "$stage" "$what"
    done < <(features) ;;
  decisions)
    while IFS= read -r n; do
      f="$(about "$briefs" "$n")"; [ -z "$f" ] || awk -F' *[|] *' '/^[|] *[0-9]/ && $5 == "open" {print $2 "\t" $3 "\t" $4}' "$f"
    done < <(features | cut -f1) ;;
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

    # A feature is written down in one place: its brief, and from the day its spec is merged, only the spec.
    while IFS=$'\t' read -r n _ name _; do
      b="$(about "$briefs" "$n")"; s="$(about "$specs" "$n")"
      case "$(grep -c . <<<"$b"),${s:+spec}" in
        0,spec) continue ;;
        0,) no "feature $n, $name, has neither a spec in $specs nor a brief in $briefs"; continue ;;
        1,spec) no "$b: feature $n has a spec now. Take what is still of use into $s and remove the brief"; continue ;;
        1,) ;;
        *) no "feature $n has more than one brief: ${b//$'\n'/, }"; continue ;;
      esac
      while IFS= read -r problem; do no "$b: $problem"; done < <(brief_problems "$b" "$n" "$name")
    done <<<"$all"
    for f in "$briefs"/*.md; do
      [ -f "$f" ] && [ "$(basename "$f")" != README.md ] || continue
      n="$(sed -nE 's/^Product map: ([0-9]+)$/\1/p' "$f")"
      cut -f1 <<<"$all" | grep -qx "${n:-none}" || no "$f: say which feature of the map it is, in one line \"Product map: <number>\""
    done
    [ "$fail" -eq 0 ] && echo "product-map: ok ($(wc -l <<<"$all") features)"
    exit "$fail" ;;
  *) sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac
