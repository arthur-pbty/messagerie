#!/usr/bin/env bash
# Les essais de l'app Android, sur un téléphone virtuel et contre un vrai serveur.
# Des noms de classes en paramètres ne lancent que celles-là : `tests.sh FriendsTest`.
set -euo pipefail
cd "$(dirname "$0")/.."

adb="$ANDROID_HOME/platform-tools/adb"
port=8499
data=$(mktemp -d)
log=target/android/server.log
stop() {
	kill "$server" 2>/dev/null || true
	[[ -z ${emulator:-} ]] || kill "$emulator" 2>/dev/null || true
	rm -rf "$data"
}

make android-engine ABIS=x86_64
cargo build --package messagerie-server
MESSAGERIE_DATA=$data MESSAGERIE_LISTEN=127.0.0.1:$port target/debug/messagerie-server >"$log" 2>&1 &
server=$!
trap stop EXIT

if ! "$adb" get-state >/dev/null 2>&1; then
	"$ANDROID_HOME/emulator/emulator" -avd messagerie -no-window -no-audio -no-boot-anim \
		-gpu swiftshader_indirect -no-metrics >target/android/emulator.log 2>&1 &
	emulator=$!
	timeout 180 "$adb" wait-for-device shell \
		'while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 1; done'
fi

android/gradlew --project-dir android --quiet testDebugUnitTest lintDebug assembleDebug assembleDebugAndroidTest
apks=android/app/build/outputs/apk
"$adb" install -r -t "$apks/debug/app-debug.apk" >/dev/null
"$adb" install -r -t "$apks/androidTest/debug/app-debug-androidTest.apk" >/dev/null

only=()
if (($#)); then
	names=$(printf ',fr.arthurp.messagerie.%s' "$@")
	only=(-e class "${names:1}")
fi
[[ -z ${PICTURES:-} ]] || only+=(-e pictures 1)
result=target/android/tests.log
"$adb" shell am instrument -w -e server "http://10.0.2.2:$port" "${only[@]}" \
	fr.arthurp.messagerie.test/androidx.test.runner.AndroidJUnitRunner | tee "$result"
# `am` réussit toujours, même quand un essai échoue.
[[ -z ${PICTURES:-} ]] || "$adb" pull /sdcard/Android/data/fr.arthurp.messagerie/files target/android/pictures
grep -q '^OK (' "$result"
