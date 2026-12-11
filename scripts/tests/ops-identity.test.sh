# Tests for scripts/ops-identity.sh (sourced by run.sh).
SCRIPTS=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# fake_snap DIR LIST CONTENT: a stand-in catav-snap at DIR/catav-snap. `--list` prints the names in
# LIST, one a line; `--scenario N ... --ops D` writes D/N-01.ops (CONTENT) and D/N-01.text.json ({}),
# and exits 2 for a name not in LIST. Prints the fake's path.
fake_snap() {
  mkdir -p "$1"
  cat >"$1/catav-snap" <<FAKE
#!/usr/bin/env bash
LIST="$2"
if [ "\$1" = "--list" ]; then
  for n in \$LIST; do echo "\$n"; done
  exit 0
fi
name=""; ops=""
while [ "\$#" -gt 0 ]; do
  case "\$1" in
    --scenario) name=\$2; shift ;;
    --ops) ops=\$2; shift ;;
  esac
  shift
done
case " \$LIST " in *" \$name "*) ;; *) exit 2 ;; esac
mkdir -p "\$ops"
printf '%s' "$3" >"\$ops/\$name-01.ops"
printf '{}' >"\$ops/\$name-01.text.json"
FAKE
  chmod +x "$1/catav-snap"
  echo "$1/catav-snap"
}

# run_with_fakes REV_LIST REV_CONTENT WORK_LIST WORK_CONTENT: runs the script on the fakes; sets rc and out.
run_with_fakes() {
  local w rev work
  w=$(mktemp -d)
  rev=$(fake_snap "$w/rev" "$1" "$2")
  work=$(fake_snap "$w/work" "$3" "$4")
  rc=0
  out=$(OPS_SNAP_REV="$rev" OPS_SNAP_WORK="$work" "$SCRIPTS/ops-identity.sh" HEAD 2>&1) || rc=$?
}

test_ops_identity_needs_one_revision() {
  rc=0; out=$("$SCRIPTS/ops-identity.sh" 2>&1) || rc=$?
  [ "$rc" -eq 2 ]; case "$out" in *"ops-identity.sh <rev>"*) ;; *) echo "$out"; return 1 ;; esac
  rc=0; "$SCRIPTS/ops-identity.sh" HEAD HEAD >/dev/null 2>&1 || rc=$?; [ "$rc" -eq 2 ]
}

test_ops_identity_refuses_an_unknown_revision() {
  rc=0; out=$("$SCRIPTS/ops-identity.sh" no-such-rev-0000 2>&1) || rc=$?
  [ "$rc" -eq 2 ]; case "$out" in *"is not a commit"*) ;; *) echo "$out"; return 1 ;; esac
}

test_ops_identity_passes_identical_streams() {
  run_with_fakes "idle typing" A "idle typing" A
  [ "$rc" -eq 0 ] || { echo "$out"; return 1; }
  case "$out" in *"2 scenes, 4 files identical"*) ;; *) echo "$out"; return 1 ;; esac
}

test_ops_identity_fails_on_a_different_stream() {
  run_with_fakes "idle typing" A "idle typing" B
  [ "$rc" -eq 1 ]
  case "$out" in *idle-01.ops*) ;; *) echo "$out"; return 1 ;; esac
}

test_ops_identity_fails_when_the_lists_differ() {
  run_with_fakes "idle typing" A "idle typing wave" A
  [ "$rc" -eq 1 ]
  case "$out" in *"the scene lists differ"*) ;; *) echo "$out"; return 1 ;; esac
}

test_ops_identity_fails_when_no_scene_is_listed() {
  run_with_fakes "" A "" A
  [ "$rc" -eq 1 ]
  case "$out" in *"no scene listed"*) ;; *) echo "$out"; return 1 ;; esac
}

test_ops_identity_fails_when_no_op_files_are_written() {
  local w
  w=$(mktemp -d)
  mkdir -p "$w/rev" "$w/work"
  printf '#!/usr/bin/env bash\n[ "$1" = "--list" ] && echo idle\nexit 0\n' >"$w/rev/catav-snap"
  cp "$w/rev/catav-snap" "$w/work/catav-snap"
  chmod +x "$w/rev/catav-snap" "$w/work/catav-snap"
  rc=0
  out=$(OPS_SNAP_REV="$w/rev/catav-snap" OPS_SNAP_WORK="$w/work/catav-snap" "$SCRIPTS/ops-identity.sh" HEAD 2>&1) || rc=$?
  [ "$rc" -eq 1 ]
  case "$out" in *"no op files written"*) ;; *) echo "$out"; return 1 ;; esac
}
