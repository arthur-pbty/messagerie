WASM_BINDGEN := 0.2.130

.PHONY: help setup test

help: ## Affiche cette aide
	@grep -E '^[a-z-]+:.*##' $(MAKEFILE_LIST) | sed -E 's/:.*## /\t/' | sort

setup: .tools/wasm-bindgen-$(WASM_BINDGEN) ## Installe les outils du projet, sans droits administrateur
	mise trust --quiet mise.toml
	mise install

# La version doit être exactement celle de la bibliothèque du même nom.
.tools/wasm-bindgen-$(WASM_BINDGEN):
	cargo install wasm-bindgen-cli --version $(WASM_BINDGEN) --locked --force --root .tools
	touch $@

test: ## Vérifie la mise en forme, le code et tous les tests
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo test --workspace
