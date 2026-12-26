WASM_BINDGEN := 0.2.130

CARGO_NDK := 4.1.2
CARGO_XWIN := 0.25.0
# Le générateur C#, et la version d'uniffi qu'il suit : la même que dans Cargo.toml.
BINDGEN_CS := v0.12.1+v0.32.2

export ANDROID_HOME ?= $(HOME)/Android/Sdk
export ANDROID_NDK_HOME ?= $(ANDROID_HOME)/ndk/30.0.16248370

XWIN = PATH="$(CURDIR)/target/windows/llvm:$(CURDIR)/.tools/bin:$$PATH" XWIN_ARCH=x86_64 AWS_LC_SYS_PREBUILT_NASM=1 \
	CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static" cargo xwin

.PHONY: android android-engine android-publish android-test build dev help linux linux-publish linux-test relay setup test wasm windows-call windows-engine windows-engine-test windows-publish windows-setup windows-test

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
	@# Les chemins de cet ordinateur ne regardent personne, et pèsent sur la page.
	RUSTFLAGS='--remap-path-prefix=$(HOME)=~' cargo build --package messagerie-wasm --target wasm32-unknown-unknown --profile wasm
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

# Compiler pour Windows accepte la licence des bibliothèques de Microsoft, que `cargo xwin`
# télécharge chez elle. Le compilateur C est celui du NDK d'Android.
.tools/cargo-xwin-$(CARGO_XWIN):
	cargo install cargo-xwin --version $(CARGO_XWIN) --locked --force --root .tools
	touch $@

.tools/uniffi-bindgen-cs-$(BINDGEN_CS):
	cargo install --git https://github.com/NordSecurity/uniffi-bindgen-cs --tag "$(BINDGEN_CS)" \
		uniffi-bindgen-cs --locked --force --root .tools
	touch $@

# PROFILE=dev compile plus vite, pour les essais.
PROFILE := app
LLVM := $(ANDROID_NDK_HOME)/toolchains/llvm/prebuilt/linux-x86_64/bin

windows-engine: .tools/cargo-xwin-$(CARGO_XWIN) .tools/uniffi-bindgen-cs-$(BINDGEN_CS) ## Construit le moteur de l'app Windows
	mkdir -p target/windows/llvm target/windows/engine
	ln -sf $(LLVM)/clang target/windows/llvm/clang-cl
	for tool in lld-link llvm-lib llvm-rc llvm-ar; do ln -sf $(LLVM)/$$tool target/windows/llvm/; done
	$(XWIN) build --target x86_64-pc-windows-msvc --package messagerie-app --profile $(PROFILE)
	# Un Windows neuf n'a pas les bibliothèques de Visual C++ : le moteur doit s'en passer.
	! $(LLVM)/llvm-objdump --private-headers target/x86_64-pc-windows-msvc/$(PROFILE:dev=debug)/messagerie_app.dll | grep -i vcruntime
	cp target/x86_64-pc-windows-msvc/$(PROFILE:dev=debug)/messagerie_app.dll target/windows/engine/
	.tools/bin/uniffi-bindgen-cs --library --no-format --config crates/app/uniffi.toml \
		--out-dir target/windows/engine target/windows/engine/messagerie_app.dll

windows-setup: .tools/cargo-xwin-$(CARGO_XWIN) ## Construit le programme qui installe l'app Windows
	mkdir -p target/windows/llvm
	for tool in lld-link llvm-lib llvm-rc llvm-ar; do ln -sf $(LLVM)/$$tool target/windows/llvm/; done
	$(XWIN) build --target x86_64-pc-windows-msvc --package messagerie-setup --bin messagerie-setup --profile $(PROFILE)
	cp target/x86_64-pc-windows-msvc/$(PROFILE:dev=debug)/messagerie-setup.exe target/windows/

windows-publish: ## Construit l'app Windows et la signe avec la clé MESSAGERIE_KEY, prête à mettre sur le site
	windows/publish.sh

windows-call: web/node_modules ## Construit la page qui porte le son et l'image des appels de l'app Windows
	mise exec -- pnpm --dir web build:call

# Ses essais sans serveur : le disque de Windows n'obéit pas aux mêmes règles.
windows-engine-test: windows-engine
	$(XWIN) test --no-run --target x86_64-pc-windows-msvc --package messagerie-app --lib --message-format=json | \
		jq -r 'select(.executable != null) | .executable' | xargs -I{} cp {} target/windows/engine-tests.exe
	windows/run.sh engine

windows-test: windows-engine windows-call ## Vérifie l'app Windows : ici, puis sur la machine Windows, qui doit être allumée
	windows/core.sh
	$(MAKE) windows-engine-test
	windows/run.sh core
	windows/run.sh screens
	mise exec -- windows/run.sh site

android-engine: .tools/cargo-ndk-$(CARGO_NDK)
	PATH="$(CURDIR)/.tools/bin:$$PATH" cargo ndk $(addprefix --target ,$(ABIS)) --platform 26 \
		--output-dir target/android/jni build --package messagerie-app --profile app
	rm -rf target/android/kotlin
	cargo run --quiet --package uniffi-bindgen -- generate --language kotlin --no-format \
		--out-dir target/android/kotlin target/android/jni/$(firstword $(ABIS))/libmessagerie_app.so

android: android-engine ## Construit l'app Android
	mise exec -- android/gradlew --project-dir android assembleRelease

android-publish: ## Signe l'app avec la clé MESSAGERIE_KEY, prête à mettre sur le site
	mise exec -- android/publish.sh

android-test: ## Vérifie l'app Android, sur un téléphone virtuel
	mise exec -- android/tests.sh

linux: ## Construit l'app Linux
	cargo build --package messagerie-linux --profile $(PROFILE)

linux-publish: ## Construit l'app Linux et la signe avec la clé MESSAGERIE_KEY, prête à mettre sur le site
	linux/publish.sh

# Chaque essai à l'écran ouvre son propre bureau, sans rien voir de celui de la personne.
linux-test: ## Vérifie l'app Linux, dans un bureau à part
	cargo clippy --package messagerie-linux --all-targets -- -D warnings
	cargo test --package messagerie-linux --lib --test logic
	cargo test --package messagerie-linux --test desk -- --test-threads=5

# L'app Linux a besoin de GTK : elle a ses essais à elle.
test: wasm web/node_modules ## Vérifie la mise en forme, le code et tous les tests
	cargo fmt --all --check
	cargo clippy --workspace --exclude messagerie-linux --all-targets -- -D warnings
	cargo clippy --package messagerie-wasm --target wasm32-unknown-unknown -- -D warnings
	cargo test --workspace --exclude messagerie-linux
	mise exec -- pnpm --dir web check
	mise exec -- pnpm --dir web test:core
	mise exec -- pnpm --dir web test:e2e
