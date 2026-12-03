PROJECT   := Catav.xcodeproj
DERIVED   := build/DerivedData
CONFIG    ?= Debug
# Uses the local identity only after scripts/setup-signing.sh proved codesign can use it
# without a keychain prompt (it writes .catav-signing); otherwise ad-hoc.
SIGN_ID   := $(shell [ -f .catav-signing ] && cat .catav-signing || echo "-")
XCB       := xcodebuild -project $(PROJECT) -derivedDataPath $(DERIVED) CODE_SIGN_IDENTITY="$(SIGN_ID)" CODE_SIGN_STYLE=Manual
PRODUCTS  := $(DERIVED)/Build/Products/$(CONFIG)
APP       := $(PRODUCTS)/Catav.app
SCENARIO  ?= typing
SNAPOUT   ?= build/snaps
ARGS      ?=

.PHONY: gen build test run stop install snap snap-parity ca-parity snap-review sign-setup clean golden-record bench energy energy-ab dmg rust-test draw-bench

gen:
	@xcodegen generate --quiet

build: gen
	@mkdir -p build
	@echo "Signing with: $(SIGN_ID)"
	@$(XCB) -scheme Catav -configuration $(CONFIG) build > build/build.log 2>&1; s=$$?; \
	  grep -E "error:|warning: .*Catav|BUILD (SUCCEEDED|FAILED)" build/build.log | grep -v "appintentsmetadataprocessor" | tail -40; exit $$s

# xcodebuild test needs Developer Mode (admin); build-for-testing + xctest does not. Runs
# CatKitTests.xctest and MacShellTests.xctest; FILTER=<Suite>[,…] narrows both (see
# scripts/run-tests.sh). Then the Rust lint and tests (rust-test), which CI needs too; a FILTER
# run skips them, as it is for the xctest suites only.
test: gen
	@mkdir -p build
	@$(XCB) -scheme Catav build-for-testing > build/test-build.log 2>&1 || (grep -E "error:" build/test-build.log | head -40; echo "** TEST BUILD FAILED **"; exit 65)
	@FILTER="$(FILTER)" scripts/run-tests.sh
	@$(if $(FILTER),echo "(FILTER set: rust-test skipped)",$(MAKE) --no-print-directory rust-test)

# Release benchmark: the standard cat vs one with 500 extra modes, transitions and rules (budget < 100 µs/frame).
bench: gen
	@mkdir -p build
	@$(XCB) -scheme Catav -configuration Release ENABLE_TESTABILITY=YES build-for-testing > build/bench-build.log 2>&1 || (grep -E "error:" build/bench-build.log | head -40; echo "** BENCH BUILD FAILED **"; exit 65)
	@CATAV_BENCH=1 xcrun xctest $(DERIVED)/Build/Products/Release/CatKitTests.xctest > build/bench.log 2>&1; \
	  grep "BENCH" build/bench.log; \
	  if grep -q "Test fiveHundredExtraBehaviorsStayWithinTheFrameBudget() passed" build/bench.log && grep -q "Test christmasPropsStayWithinTheEnergyBudget() passed" build/bench.log \
	     && grep -q "Test newYearPropsStayWithinTheEnergyBudget() passed" build/bench.log; then echo "** BENCH OK **"; else echo "** BENCH FAILED **"; exit 1; fi

# Real energy use: the Release app shows the cat in a floating panel (bottom-left) for 40 s per preset,
# Christmas off and on, idle, asleep and typing (demo typing at 8 keys/s), twice each, and prints its
# own and WindowServer's CPU. Doesn't touch the installed app or any setting. Keep the display awake
# and the Mac otherwise quiet. PRESETS="<preset> …" picks some (Catav/Debug/EnergyProbe.swift).
energy: gen
	@mkdir -p build
	@$(XCB) -scheme Catav -configuration Release build > build/energy-build.log 2>&1 || (grep -E "error:" build/energy-build.log | head -40; echo "** ENERGY BUILD FAILED **"; exit 65)
	@for run in 1 2; do for p in $(or $(PRESETS),idle idle-christmas asleep asleep-christmas idle-newyear-waves idle-backlight typing); do \
	  caffeinate -d "$(DERIVED)/Build/Products/Release/Catav.app/Contents/MacOS/Catav" -CatavEnergyProbe $$p 2>/dev/null | grep ENERGY; \
	done; done

# The energy gate's reading: this checkout's Release app against `main`'s Swift app, interleaved
# preset by preset in one session (scripts/energy-ab.sh). ROUNDS, PRESETS and BASE=<ref> pass through.
energy-ab:
	@ROUNDS="$(ROUNDS)" PRESETS="$(PRESETS)" BASE="$(BASE)" scripts/energy-ab.sh

# A signed DMG for a release: build/Catav-<version>.dmg and its .sha256. Signed with the release
# identity (scripts/setup-release-signing.sh), optionally from a given keychain (CI).
RELEASE_ID       ?= Catav Release
RELEASE_KEYCHAIN ?=
dmg: gen
	@mkdir -p build
	@xcodebuild -project $(PROJECT) -derivedDataPath $(DERIVED) -scheme Catav -configuration Release \
	  CODE_SIGN_IDENTITY="$(RELEASE_ID)" CODE_SIGN_STYLE=Manual \
	  $(if $(RELEASE_KEYCHAIN),OTHER_CODE_SIGN_FLAGS="--keychain $(RELEASE_KEYCHAIN)") \
	  build > build/dmg-build.log 2>&1 || (grep -E "error:" build/dmg-build.log | head -40; echo "** DMG BUILD FAILED **"; exit 65)
	@scripts/make-dmg.sh "$(DERIVED)/Build/Products/Release/Catav.app" build

# WARNING: overwrites the behavior golden master (rust/catav-core/tests/fixtures/golden) with what
# Rust produces now. Only on a known-good baseline. (CATAV_GOLDEN_OUT=<dir> records elsewhere.)
golden-record:
	@export PATH="$$PATH:$(RUSTUP_BIN)"; cd rust && CATAV_RECORD_GOLDEN=1 cargo test -p catav-core --test golden

run: build stop
	@open -n "$(APP)" --args $(ARGS)

stop:
	@pkill -x Catav 2>/dev/null || true

install:
	@$(MAKE) build CONFIG=Release
	@mkdir -p "$(HOME)/Applications"
	@rm -rf "$(HOME)/Applications/Catav.app"
	@ditto "$(DERIVED)/Build/Products/Release/Catav.app" "$(HOME)/Applications/Catav.app"
	@echo "Installed to $(HOME)/Applications/Catav.app"

snap: gen
	@mkdir -p build $(SNAPOUT)
	@$(XCB) -scheme catsnap -configuration Debug build > build/snap-build.log 2>&1 || (grep -E "error:" build/snap-build.log | head -30; exit 1)
	@$(PRODUCTS)/catsnap --scenario $(SCENARIO) --out $(SNAPOUT) $(SNAPARGS)

# Phase 2 parity: the Swift catsnap and the Rust catav-snap render the same scenes into
# build/parity/ and catav-snap compares them (text excluded). ONLY=<glob,…> SIZES="140 240"
# THEMES=gallery JOBS=<n>; see scripts/snap-parity.sh.
snap-parity:
	@SIGN_ID="$(SIGN_ID)" ONLY="$(ONLY)" SIZES="$(SIZES)" THEMES="$(THEMES)" JOBS="$(JOBS)" \
	  PATH="$$PATH:$(RUSTUP_BIN)" scripts/snap-parity.sh

# Phase 3a: the Mac's Core Animation drawing against Swift catsnap. catav-snap writes the scenes'
# frames as layer op streams, the Debug app's LayerExecutor draws them (-CatavLayerSnap) and
# catav-snap compares them with Swift's, no known deviations, into build/parity/ca/.
# ONLY=<glob,…> SIZES="140 240" THEMES=gallery JOBS=<n>; see scripts/ca-parity.sh.
ca-parity:
	@SIGN_ID="$(SIGN_ID)" ONLY="$(ONLY)" SIZES="$(SIZES)" THEMES="$(THEMES)" JOBS="$(JOBS)" \
	  PATH="$$PATH:$(RUSTUP_BIN)" scripts/ca-parity.sh

# Review sheets of the last parity run (Swift | Rust | difference per scene, an overview, and the
# app's on-screen animations drawn by Rust) into build/parity/review/; see its README.md. Run
# `make snap-parity THEMES=gallery` (it covers 240 pt) first. SIZE=<pt> picks another size.
snap-review:
	@export PATH="$$PATH:$(RUSTUP_BIN)"; cd rust && cargo build --release -q -p catav-snap
	@rust/target/release/catav-snap review --size $(or $(SIZE),240)

sign-setup:
	@scripts/setup-signing.sh

clean:
	@rm -rf build $(PROJECT)

# Homebrew's rustup is keg-only (cargo isn't on PATH); a cargo already on PATH wins.
RUSTUP_BIN := $(shell command -v brew >/dev/null 2>&1 && echo "$$(brew --prefix rustup 2>/dev/null)/bin" || echo /opt/homebrew/opt/rustup/bin)

# clippy.toml (the float rules) is only enforced here, so lint before testing.
rust-test:
	@export PATH="$$PATH:$(RUSTUP_BIN)"; cd rust && cargo clippy --all-targets -- -D warnings && cargo test

# The Rust renderer's cost per frame (rust/catav-draw/benches/render.rs), release build: idle, typing,
# asleep, Christmas and New Year at 240 pt (idle and typing at 140 too), app and parity configs, and
# the Mac's path (`mac`: step, apply and layer diff, with allocations per frame).
# CATAV_BENCH_FRAMES, CATAV_BENCH_RUNS and CATAV_BENCH_ONLY=<name prefix,…> narrow it;
# CATAV_BENCH_MAC=1 prints the `mac` lines only.
draw-bench:
	@export PATH="$$PATH:$(RUSTUP_BIN)"; cd rust && CATAV_BENCH=1 cargo test --release -q -p catav-draw --test render -- --nocapture
