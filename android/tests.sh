#!/usr/bin/env bash
# Les essais de l'app Android, sur un téléphone virtuel et contre un vrai serveur.
# Des noms de classes en paramètres ne lancent que celles-là : `tests.sh FriendsTest`.
# `tests.sh site` ne lance que l'app et le site ensemble.
set -euo pipefail
cd "$(dirname "$0")/.."

adb="$ANDROID_HOME/platform-tools/adb"
port=8499
parts=12
data=$(mktemp -d)
servers=()
stop() {
	kill "${servers[@]}" 2>/dev/null || true
	if [[ -n ${emulator:-} ]]; then
		kill "$emulator" 2>/dev/null || true
		# Encore à moitié là, il ferait échouer le lancement suivant.
		wait "$emulator" || true
	fi
	rm -rf "$data"
}

make android-engine ABIS=x86_64
cargo build --package messagerie-server
trap stop EXIT
# Un serveur par part : chacun n'accepte que vingt inscriptions de la même adresse.
for ((part = 0; part < parts; part++)); do
	mkdir "$data/$part"
	# Google n'accepte de réveiller un téléphone que pour un site qui a une adresse.
	MESSAGERIE_SITE=https://messagerie.arthurp.fr MESSAGERIE_DATA=$data/$part MESSAGERIE_LISTEN=127.0.0.1:$((port + part)) \
		target/debug/messagerie-server >"target/android/server-$part.log" 2>&1 &
	servers+=($!)
done

# Devant la caméra de derrière : le QR code d'un autre site.
camera=$PWD/target/android/camera.png
cp android/other-code.png "$camera"
if ! "$adb" get-state >/dev/null 2>&1; then
	"$ANDROID_HOME/emulator/emulator" -avd messagerie -no-window -no-audio -no-boot-anim \
		-camera-back "imagefile:$camera" -camera-front emulated \
		-gpu swiftshader_indirect -no-metrics -no-snapshot-save >target/android/emulator.log 2>&1 &
	emulator=$!
	timeout 180 "$adb" wait-for-device shell \
		'while [ "$(getprop sys.boot_completed)" != 1 ]; do sleep 1; done'
	# Il repart d'une image de sa mémoire, et croit tenir encore le lien d'alors avec Google.
	"$adb" shell 'cmd connectivity airplane-mode enable; sleep 3; cmd connectivity airplane-mode disable'
fi

final=()
[[ ${1:-site} != site ]] || final=(lintTrial assembleTrial)
android/gradlew --project-dir android --quiet testDebugUnitTest lintDebug assembleDebug assembleDebugAndroidTest "${final[@]}"
apks=android/app/build/outputs/apk
"$adb" install -r -t "$apks/debug/app-debug.apk" >/dev/null
"$adb" install -r -t "$apks/androidTest/debug/app-debug-androidTest.apk" >/dev/null
if ((${#final[@]})); then
	"$adb" install -r -t "$apks/trial/app-trial.apk" >/dev/null
	"$adb" install -r -t android/trial/build/outputs/apk/trial/trial-trial.apk >/dev/null
fi

only=()
if (($#)); then
	names=$(printf ',fr.arthurp.messagerie.%s' "$@")
	only=(-e class "${names:1}")
fi
[[ -z ${PICTURES:-} ]] || only+=(-e pictures 1)
result=target/android/tests.log
: >"$result"
[[ ${1:-} != site ]] || parts=0
for ((part = 0; part < parts; part++)); do
	"$adb" shell am instrument -w -e server "http://10.0.2.2:$((port + part))" \
		-e numShards "$parts" -e shardIndex "$part" "${only[@]}" \
		fr.arthurp.messagerie.test/androidx.test.runner.AndroidJUnitRunner | tee -a "$result"
done
# `am` réussit toujours, même quand un essai échoue.
[[ -z ${PICTURES:-} ]] || "$adb" pull /sdcard/Android/data/fr.arthurp.messagerie/files target/android/pictures
if ((${#final[@]})); then
	# L'app et le site ensemble : le site, dans Chrome, mène l'essai.
	MESSAGERIE_ADB=$adb MESSAGERIE_CAMERA=$camera pnpm --dir web exec playwright test android.spec.ts
fi
passed=$(grep -c '^OK (' "$result" || true)
[[ $passed == "$parts" ]]
