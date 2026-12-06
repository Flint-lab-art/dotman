SHELL := /bin/sh
.DEFAULT_GOAL := help

CARGO ?= cargo
PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
TARGET ?= $(shell rustc -vV | sed -n 's/^host: //p')
VERSION ?= $(shell sed -n 's/^version = "\([^"]*\)"$$/\1/p' Cargo.toml | head -n 1)
TAG ?= v$(VERSION)
DIST_DIR ?= dist
ZSH_COMPLETION_DIR ?= $(HOME)/.zfunc
BIN_SUFFIX := $(if $(findstring windows,$(TARGET)),.exe,)

.PHONY: help build dev release test check fmt clippy install install-dev completions-zsh package package-dev package-release clean

help: ## Show available targets
	@awk 'BEGIN {FS = ":.*##"} /^[a-zA-Z_-]+:.*##/ {printf "%-18s %s\n", $$1, $$2}' $(MAKEFILE_LIST)

build: dev ## Build the debug binary

dev: ## Build the debug binary
	$(CARGO) build --locked --target $(TARGET)

release: ## Build the optimized binary
	$(CARGO) build --release --locked --target $(TARGET)

test: ## Run unit and integration tests
	$(CARGO) test --locked --all-targets --all-features

fmt: ## Check Rust formatting
	$(CARGO) fmt --all -- --check

clippy: ## Run Clippy with warnings denied
	$(CARGO) clippy --locked --all-targets --all-features -- -D warnings

check: fmt test clippy ## Run all local checks

install: release ## Install the optimized binary (override PREFIX or BINDIR)
	@mkdir -p "$(BINDIR)"
	install -m 755 "target/$(TARGET)/release/dotman$(BIN_SUFFIX)" "$(BINDIR)/dotman$(BIN_SUFFIX)"
	@printf 'Installed to %s\n' "$(BINDIR)/dotman$(BIN_SUFFIX)"

install-dev: dev ## Install the debug binary (override PREFIX or BINDIR)
	@mkdir -p "$(BINDIR)"
	install -m 755 "target/$(TARGET)/debug/dotman$(BIN_SUFFIX)" "$(BINDIR)/dotman$(BIN_SUFFIX)"
	@printf 'Installed to %s\n' "$(BINDIR)/dotman$(BIN_SUFFIX)"

completions-zsh: release ## Install zsh completion to ZSH_COMPLETION_DIR
	@mkdir -p "$(ZSH_COMPLETION_DIR)"
	"target/$(TARGET)/release/dotman$(BIN_SUFFIX)" completions zsh > "$(ZSH_COMPLETION_DIR)/_dotman"
	@printf 'Installed zsh completion to %s\n' "$(ZSH_COMPLETION_DIR)/_dotman"

package: package-release ## Create the formal release archive

package-dev: dev ## Package the debug binary for local testing
	@mkdir -p "$(DIST_DIR)"
	@stage="$$(mktemp -d)"; trap 'rm -rf "$$stage"' EXIT HUP INT TERM; \
	name="dotman-$(VERSION)-dev-$(TARGET)"; mkdir "$$stage/$$name"; \
	cp "target/$(TARGET)/debug/dotman$(BIN_SUFFIX)" "$$stage/$$name/"; \
	cp README.md README.zh-CN.md manifest.example.toml "$$stage/$$name/"; \
	tar -czf "$(DIST_DIR)/$$name.tar.gz" -C "$$stage" "$$name"

package-release: release ## Package the optimized binary for distribution
	@mkdir -p "$(DIST_DIR)"
	@stage="$$(mktemp -d)"; trap 'rm -rf "$$stage"' EXIT HUP INT TERM; \
	name="dotman-$(TAG)-$(TARGET)"; mkdir "$$stage/$$name"; \
	cp "target/$(TARGET)/release/dotman$(BIN_SUFFIX)" "$$stage/$$name/"; \
	cp README.md README.zh-CN.md manifest.example.toml "$$stage/$$name/"; \
	tar -czf "$(DIST_DIR)/$$name.tar.gz" -C "$$stage" "$$name"

clean: ## Remove build and package output
	$(CARGO) clean
	rm -rf "$(DIST_DIR)"
