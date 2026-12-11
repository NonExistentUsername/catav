# Tests for scripts/size-ledger.sh (sourced by run.sh).
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# fake_app: makes W with a Catav.app whose executable is 12345 real bytes (du counts blocks).
fake_app() {
  W=$(mktemp -d)
  mkdir -p "$W/Catav.app/Contents/MacOS"
  head -c 12345 /dev/zero >"$W/Catav.app/Contents/MacOS/Catav"
}

test_size_ledger_writes_the_header_and_two_rows() {
  fake_app
  SIZE_LEDGER="$W/ledger.tsv" "$SCRIPTS/size-ledger.sh" "$W/Catav.app" >/dev/null
  [ "$(sed -n 1p "$W/ledger.tsv")" = "$(printf 'date\trev\tartifact\tbytes')" ]
  [ "$(wc -l <"$W/ledger.tsv" | tr -d ' ')" = 3 ]
  [ "$(sed -n 2p "$W/ledger.tsv" | awk -F'\t' '{print $3}')" = "Catav.app" ]
  [ "$(sed -n 2p "$W/ledger.tsv" | awk -F'\t' '{print $4}')" = "$(( $(du -sk "$W/Catav.app" | cut -f1) * 1024 ))" ]
  [ "$(sed -n 3p "$W/ledger.tsv" | awk -F'\t' '{print $3}')" = "Catav.app/Contents/MacOS/Catav" ]
  [ "$(sed -n 3p "$W/ledger.tsv" | awk -F'\t' '{print $4}')" = 12345 ]
}

test_size_ledger_appends() {
  fake_app
  SIZE_LEDGER="$W/ledger.tsv" "$SCRIPTS/size-ledger.sh" "$W/Catav.app" >/dev/null
  SIZE_LEDGER="$W/ledger.tsv" "$SCRIPTS/size-ledger.sh" "$W/Catav.app" >/dev/null
  [ "$(wc -l <"$W/ledger.tsv" | tr -d ' ')" = 5 ]
  [ "$(grep -c '^date' "$W/ledger.tsv")" = 1 ]
}

test_size_ledger_marks_the_date_and_revision() {
  fake_app
  SIZE_LEDGER="$W/ledger.tsv" "$SCRIPTS/size-ledger.sh" "$W/Catav.app" >/dev/null
  sed -n 2p "$W/ledger.tsv" | awk -F'\t' '{print $1}' | grep -Eq '^[0-9]{4}-[0-9]{2}-[0-9]{2}$'
  sed -n 2p "$W/ledger.tsv" | awk -F'\t' '{print $2}' | grep -Eq '^[0-9a-f]{7,}(-dirty)?$'
}

test_size_ledger_refuses_a_path_without_the_app() {
  W=$(mktemp -d)
  mkdir "$W/Other.app"
  local rc=0
  SIZE_LEDGER="$W/ledger.tsv" "$SCRIPTS/size-ledger.sh" "$W/Other.app" >/dev/null 2>&1 || rc=$?
  [ "$rc" = 2 ]
  [ ! -e "$W/ledger.tsv" ]
}
