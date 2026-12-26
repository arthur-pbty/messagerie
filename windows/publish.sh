#!/usr/bin/env bash
# Construit l'app et son installateur, signe l'annonce de cette version, et range ce que le
# site en propose dans `target/windows.tar.gz`, à ouvrir dans le dossier du site. La clé est la
# même que pour Android : le fichier `MESSAGERIE_KEY`. Son mot de passe se tape, ou se lit dans
# `MESSAGERIE_KEY_PASSWORD`. La machine Windows doit être allumée.
set -euo pipefail
cd "$(dirname "$0")/.."

key=${MESSAGERIE_KEY:?le fichier de la clé de signature}
site=target/windows/site

# Le numéro de version est le nombre de changements enregistrés.
if [[ -n $(git status --porcelain) || $(git rev-parse --is-shallow-repository) == true ]]; then
	echo "Il reste des changements à enregistrer, ou l'historique est incomplet." >&2
	exit 1
fi
make windows-engine windows-call windows-setup
windows/run.sh package

rm -rf "$site"
mkdir -p "$site/windows"
cp target/windows/Messagerie-installer.exe "$site/windows/"
version=$(git rev-list --count HEAD)
installer=$site/windows/Messagerie-installer.exe

# Ce que l'app vérifie avant de se mettre à jour : `crates/app/src/updates.rs` le relit.
password=()
if [[ -n ${MESSAGERIE_KEY_PASSWORD:-} ]]; then password=(-passin env:MESSAGERIE_KEY_PASSWORD); fi
signed=$(mktemp)
trap 'rm -f "$signed"' EXIT
printf 'Messagerie pour Windows\n%s\n%s\n%s\n' \
	"$version" "$(stat -c %s "$installer")" "$(sha256sum "$installer" | cut -d' ' -f1)" >"$signed"
{
	openssl dgst -sha256 -sign <(openssl pkcs12 -in "$key" "${password[@]}" -nocerts -nodes) "$signed" | base64 -w0
	echo
	cat "$signed"
} >"$site/windows/annonce.txt"

# Signée par une autre clé, aucune app déjà installée ne l'accepterait.
known=$(sed -n '/Convert.FromBase64String($/,/);/p' windows/App/Place.cs | grep -oE '"[A-Za-z0-9+/=]+"' | tr -d '"\n')
mine=$(openssl pkcs12 -in "$key" "${password[@]}" -nokeys | openssl x509 -pubkey -noout |
	openssl rsa -pubin -RSAPublicKey_out -outform DER 2>/dev/null | base64 -w0)
if [[ $known != "$mine" ]]; then
	echo "Cette clé n'est pas celle que connaît l'app : voir windows/App/Place.cs." >&2
	exit 1
fi

# L'installateur avant l'annonce : pendant la copie, l'ancienne annonce refuse le nouveau fichier.
tar czf target/windows.tar.gz -C "$site" windows/Messagerie-installer.exe windows/annonce.txt
echo "Version $version : target/windows.tar.gz"
