#!/usr/bin/env bash
# Les essais de la logique de l'app Windows, sur ce PC et contre un vrai serveur.
# Les paramètres vont aux essais : `core.sh --filter-class '*SessionTest'`.
set -euo pipefail
cd "$(dirname "$0")/.."

port=8498
data=$(mktemp -d)
stop() {
	kill "${server:-}" 2>/dev/null || true
	rm -rf "$data"
}
trap stop EXIT

# Le C# est écrit par `make windows-engine`, et vaut pour les deux systèmes.
cargo build --quiet --package messagerie-app --package messagerie-server
cp target/debug/libmessagerie_app.so target/windows/engine/
mise exec -- dotnet build windows/Tests --verbosity quiet --nologo
MESSAGERIE_DATA=$data MESSAGERIE_LISTEN=127.0.0.1:$port target/debug/messagerie-server >target/windows/server.log 2>&1 &
server=$!
MESSAGERIE_SERVER=http://127.0.0.1:$port target/windows/bin/Tests/Debug/net10.0/Tests "$@"
