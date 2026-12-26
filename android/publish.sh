#!/usr/bin/env bash
# Signe l'app et range ce que le site en propose dans `target/android.tar.gz`, à ouvrir
# dans le dossier du site. La clé est le fichier `MESSAGERIE_KEY`. Son mot de passe se tape,
# ou se lit dans `MESSAGERIE_KEY_PASSWORD`.
set -euo pipefail
cd "$(dirname "$0")/.."

key=${MESSAGERIE_KEY:?le fichier de la clé de signature}
tools=$ANDROID_HOME/build-tools/37.0.0
site=target/android/site
app=$site/android/messagerie.apk

# Le numéro de version est le nombre de changements enregistrés.
if [[ -n $(git status --porcelain) || $(git rev-parse --is-shallow-repository) == true ]]; then
	echo "Il reste des changements à enregistrer, ou l'historique est incomplet." >&2
	exit 1
fi
make android

rm -rf "$site"
mkdir -p "$site/android" "$site/.well-known"
password=()
if [[ -n ${MESSAGERIE_KEY_PASSWORD:-} ]]; then password=(--ks-pass env:MESSAGERIE_KEY_PASSWORD); fi
"$tools/apksigner" sign --ks "$key" "${password[@]}" --v4-signing-enabled false --out "$app" \
	android/app/build/outputs/apk/release/app-release-unsigned.apk

"$tools/aapt2" dump badging "$app" | sed -nE "s/^package:.* versionCode='([0-9]+)'.*/\1/p" >"$site/android/version.txt"
[[ -s $site/android/version.txt ]]

# Android y lit que les liens de ce site peuvent s'ouvrir dans cette app.
print=$("$tools/apksigner" verify --print-certs "$app" |
	sed -nE 's/^.*certificate SHA-256 digest: ([0-9a-f]{64})$/\1/p' | head -1 | tr a-f A-F | sed 's/../&:/g; s/:$//')
[[ -n $print ]]
cat >"$site/.well-known/assetlinks.json" <<JSON
[
  {
    "relation": ["delegate_permission/common.handle_all_urls"],
    "target": {
      "namespace": "android_app",
      "package_name": "fr.arthurp.messagerie",
      "sha256_cert_fingerprints": ["$print"]
    }
  }
]
JSON

tar czf target/android.tar.gz -C "$site" android .well-known
echo "Version $(<"$site/android/version.txt"), empreinte $print : target/android.tar.gz"
