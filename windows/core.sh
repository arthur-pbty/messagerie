#!/usr/bin/env bash
# Les essais de la logique de l'app Windows, sur ce PC et contre un vrai serveur.
# Les paramètres vont aux essais : `core.sh -class '*SessionTest'`.
set -euo pipefail
cd "$(dirname "$0")/.."

port=8498
data=$(mktemp -d)
stop() {
	kill $(jobs -p) 2>/dev/null || true
	rm -rf "$data"
}
trap stop EXIT

# Le C# est écrit par `make windows-engine`, et vaut pour les deux systèmes.
cargo build --quiet --package messagerie-app --package messagerie-server
cp target/debug/libmessagerie_app.so target/windows/engine/
mise exec -- dotnet build windows/Tests --verbosity quiet --nologo
# Un serveur n'accepte que vingt inscriptions de la même adresse : les appels ont le leur.
serve() {
	mkdir "$data/$1"
	MESSAGERIE_DATA=$data/$1 MESSAGERIE_LISTEN=127.0.0.1:$1 target/debug/messagerie-server >"target/windows/server-$1.log" 2>&1 &
}
serve $port
serve $((port + 1))
MESSAGERIE_SERVER=http://127.0.0.1:$port MESSAGERIE_SERVER_FOR_CALLS=http://127.0.0.1:$((port + 1)) \
	target/windows/bin/Tests/Debug/net10.0/Tests "$@"
