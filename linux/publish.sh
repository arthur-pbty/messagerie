#!/usr/bin/env bash
# Construit l'app, signe l'annonce de cette version, et range ce que le site en propose dans
# `target/linux.tar.gz`, à ouvrir dans le dossier du site. La clé est la même que pour Android :
# le fichier `MESSAGERIE_KEY`. Son mot de passe se tape, ou se lit dans `MESSAGERIE_KEY_PASSWORD`.
set -euo pipefail
cd "$(dirname "$0")/.."

key=${MESSAGERIE_KEY:?le fichier de la clé de signature}
site=target/linux/site

# Le numéro de version est le nombre de changements enregistrés.
if [[ -n $(git status --porcelain) || $(git rev-parse --is-shallow-repository) == true ]]; then
	echo "Il reste des changements à enregistrer, ou l'historique est incomplet." >&2
	exit 1
fi
password=()
if [[ -n ${MESSAGERIE_KEY_PASSWORD:-} ]]; then password=(-passin env:MESSAGERIE_KEY_PASSWORD); fi

# Signée par une autre clé, aucune app déjà installée ne l'accepterait.
known=$(sed -n '/^const KEY/,/";$/p' linux/src/ui/mod.rs | sed 's/^const KEY: &str = //' | tr -d '"; \\\n')
mine=$(openssl pkcs12 -in "$key" "${password[@]}" -nokeys | openssl x509 -pubkey -noout |
	openssl rsa -pubin -RSAPublicKey_out -outform DER 2>/dev/null | base64 -w0)
if [[ $known != "$mine" ]]; then
	echo "Cette clé n'est pas celle que connaît l'app : voir linux/src/ui/mod.rs." >&2
	exit 1
fi

version=$(git rev-list --count HEAD)
# Les chemins de cet ordinateur ne regardent personne.
RUSTFLAGS="--remap-path-prefix=$HOME=~" MESSAGERIE_VERSION=$version make linux PROFILE=app
app=$site/linux/messagerie
rm -rf "$site"
mkdir -p "$site/linux"
install -m 755 target/app/messagerie "$app"
[[ $("$app" --version) == "$version" ]]
# Celui de Debian 13. Un programme qui en demande un plus récent n'y démarrerait pas.
newest=$(objdump -T "$app" | grep -oE 'GLIBC_[0-9.]+' | sed 's/GLIBC_//' | sort -Vu | tail -1)
if [[ $(printf '%s\n2.41\n' "$newest" | sort -V | tail -1) != 2.41 ]]; then
	echo "L'app demande la glibc $newest : Debian 13 n'a que la 2.41." >&2
	exit 1
fi
# Une archive garde le droit de lancer le programme, qu'un téléchargement perdrait.
tar czf "$site/linux/messagerie.tar.gz" --owner=0 --group=0 -C "$site/linux" messagerie

# Ce que l'app vérifie avant de se mettre à jour : `crates/app/src/updates.rs` le relit.
signed=$(mktemp)
trap 'rm -f "$signed"' EXIT
printf 'Messagerie pour Linux\n%s\n%s\n%s\n' \
	"$version" "$(stat -c %s "$app")" "$(sha256sum "$app" | cut -d' ' -f1)" >"$signed"
{
	openssl dgst -sha256 -sign <(openssl pkcs12 -in "$key" "${password[@]}" -nocerts -nodes) "$signed" | base64 -w0
	echo
	cat "$signed"
} >"$site/linux/annonce.txt"

# L'app avant l'annonce : pendant la copie, l'ancienne annonce refuse le nouveau fichier.
tar czf target/linux.tar.gz -C "$site" linux/messagerie linux/messagerie.tar.gz linux/annonce.txt
echo "Version $version : target/linux.tar.gz"
