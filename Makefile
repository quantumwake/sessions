# Build the web UI, then the binary that embeds it.
PREFIX ?= $(HOME)/.local
BIN    := target/release/sessions

.PHONY: all web build test install uninstall serve clean

all: build

web/node_modules: web/package-lock.json
	cd web && npm ci --no-audit --no-fund
	@touch $@

web: web/node_modules
	cd web && npm run build
	@touch src/adapters/http.rs  # rust-embed re-reads web/dist

build: web
	cargo build --release

test: web
	cargo test
	cd web && npm test

install: build
	install -d $(PREFIX)/bin
	install -m 0755 $(BIN) $(PREFIX)/bin/sessions

uninstall:
	rm -f $(PREFIX)/bin/sessions

serve: build
	$(BIN) serve

clean:
	cargo clean
	rm -rf web/dist web/node_modules
