WASM_BINDGEN := 0.2.130

CARGO_NDK := 4.1.2

export ANDROID_HOME ?= $(HOME)/Android/Sdk
export ANDROID_NDK_HOME ?= $(ANDROID_HOME)/ndk/30.0.16248370

.PHONY: android android-engine android-publish android-test build dev help relay setup test wasm

help: ## Affiche cette aide
	@grep -E '^[a-z-]+:.*##' $(MAKEFILE_LIST) | sed -E 's/:.*## /\t/' | sort

setup: .tools/wasm-bindgen-$(WASM_BINDGEN) ## Installe les outils du projet, sans droits administrateur
	mise trust --quiet mise.toml
	mise install

# La version doit être exactement celle de la bibliothèque du même nom.
.tools/wasm-bindgen-$(WASM_BINDGEN):
	cargo install wasm-bindgen-cli --version $(WASM_BINDGEN) --locked --force --root .tools
	touch $@

wasm: .tools/wasm-bindgen-$(WASM_BINDGEN) ## Compile le noyau pour le navigateur
	cargo build --package messagerie-wasm --target wasm32-unknown-unknown --profile wasm
	.tools/bin/wasm-bindgen --target web --remove-name-section --remove-producers-section \
		--out-dir web/src/core/pkg target/wasm32-unknown-unknown/wasm/messagerie_wasm.wasm

web/node_modules: web/package.json web/pnpm-lock.yaml
	mise exec -- pnpm --dir web install --frozen-lockfile
	touch $@

dev: wasm web/node_modules ## Lance le serveur et le site, qui se recharge à chaque modification
	cargo build --package messagerie-server
	MESSAGERIE_DATA=data target/debug/messagerie-server & trap "kill $$!" EXIT; mise exec -- pnpm --dir web dev

build: wasm web/node_modules ## Construit le serveur et le site, prêts à être installés
	cargo build --release --package messagerie-server
	mise exec -- pnpm --dir web build

# Les paquets d'Arch Linux, extraits sans rien installer.
relay: target/relay/usr/bin/turnserver ## Télécharge le relais d'appels, pour les tests seulement

target/relay/usr/bin/turnserver: web/tests/relay.sha256
	mkdir -p target/relay/paquets
	cd target/relay/paquets && for file in $$(cut -d' ' -f3 ../../../$<); do \
		test -f $$file || curl --fail --location --remote-name \
			https://archive.archlinux.org/packages/$$(echo $$file | cut -c1)/$${file%%-*}/$$file || exit 1; \
	done
	cd target/relay/paquets && sha256sum --check --quiet ../../../$<
	for file in $$(cut -d' ' -f3 $<); do tar --extract --file target/relay/paquets/$$file --directory target/relay usr || exit 1; done
	touch $@

.tools/cargo-ndk-$(CARGO_NDK):
	cargo install cargo-ndk --version $(CARGO_NDK) --locked --force --root .tools
	touch $@

# ABIS=x86_64 suffit au téléphone virtuel.
ABIS := arm64-v8a armeabi-v7a x86_64

android-engine: .tools/cargo-ndk-$(CARGO_NDK)
	PATH="$(CURDIR)/.tools/bin:$$PATH" cargo ndk $(addprefix --target ,$(ABIS)) --platform 26 \
		--output-dir target/android/jni build --package messagerie-app --profile app
	cargo run --quiet --package uniffi-bindgen -- generate --language kotlin --no-format \
		--out-dir target/android/kotlin src:messagerie-app

android: android-engine ## Construit l'app Android
	mise exec -- android/gradlew --project-dir android assembleRelease

android-publish: ## Signe l'app avec la clé MESSAGERIE_KEY, prête à mettre sur le site
	mise exec -- android/publish.sh

android-test: ## Vérifie l'app Android, sur un téléphone virtuel
	mise exec -- android/tests.sh

test: wasm web/node_modules ## Vérifie la mise en forme, le code et tous les tests
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo clippy --package messagerie-wasm --target wasm32-unknown-unknown -- -D warnings
	cargo test --workspace
	mise exec -- pnpm --dir web check
	mise exec -- pnpm --dir web test:core
	mise exec -- pnpm --dir web test:e2e
