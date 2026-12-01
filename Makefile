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

.PHONY: gen build test run stop install snap sign-setup clean catart art-template art-placeholder review

gen:
	@xcodegen generate --quiet

build: gen
	@mkdir -p build
	@echo "Signing with: $(SIGN_ID)"
	@$(XCB) -scheme Catav -configuration $(CONFIG) build > build/build.log 2>&1; s=$$?; \
	  grep -E "error:|warning: .*Catav|BUILD (SUCCEEDED|FAILED)" build/build.log | grep -v "appintentsmetadataprocessor" | tail -40; exit $$s

# xcodebuild test needs Developer Mode (admin); build-for-testing + xctest does not.
test: gen
	@mkdir -p build
	@$(XCB) -scheme Catav build-for-testing > build/test-build.log 2>&1 || (grep -E "error:" build/test-build.log | head -40; echo "** TEST BUILD FAILED **"; exit 65)
	@xcrun xctest $(DERIVED)/Build/Products/Debug/CatKitTests.xctest $(if $(FILTER),-XCTest $(FILTER),) > build/test.log 2>&1; s=$$?; \
	  grep -E "✘|recorded an issue|Test run with|error:" build/test.log | tail -60; \
	  if [ $$s -eq 0 ]; then echo "** TEST SUCCEEDED **"; else echo "** TEST FAILED **"; fi; exit $$s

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

catart: gen
	@mkdir -p build
	@$(XCB) -scheme catart -configuration Debug build > build/catart-build.log 2>&1 || (grep -E "error:" build/catart-build.log | head -30; exit 1)

# The illustrator's template, generated from the app's layout (commit the result).
art-template: catart
	@$(DERIVED)/Build/Products/Debug/catart template --out docs/art/catav-template.svg

# Art review set: in-app pose sheet + videos of every behavior, rendered with the art in $(ART).
ART ?= build/art-placeholder
REVIEW_SCENES := typing fallAsleep wake petting secure action:wave action:groom action:yawn action:stretch
review: gen
	@mkdir -p build/review
	@$(XCB) -scheme catsnap -configuration Debug build > build/snap-build.log 2>&1 || (grep -E "error:" build/snap-build.log | head -30; exit 1)
	@$(PRODUCTS)/catsnap --scenario posesheet --art $(ART) --out build/review
	@for s in $(REVIEW_SCENES); do $(PRODUCTS)/catsnap --scenario $$s --art $(ART) --video --out build/review || exit 1; done

# Placeholder art bundle for development and review tooling (build/ is git-ignored; never shipped).
art-placeholder: catart
	@$(DERIVED)/Build/Products/Debug/catart placeholder --out build/art-placeholder.svg
	@$(DERIVED)/Build/Products/Debug/catart import build/art-placeholder.svg --out build/art-placeholder

sign-setup:
	@scripts/setup-signing.sh

clean:
	@rm -rf build $(PROJECT)
