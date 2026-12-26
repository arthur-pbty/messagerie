#!/usr/bin/env bash
# Compile et essaie l'app sur la machine Windows, pilotée par SSH.
#   run.sh app            compile l'app et ses essais à l'écran
#   run.sh engine         les essais du moteur sur ce disque ; voir make windows-engine-test
#   run.sh core           les essais de la logique, sous Windows
#   run.sh screens        les essais à l'écran ; leurs images vont dans target/windows/pictures
#                         avec TRIMMED=1, sur l'app allégée comme la version finale
#   run.sh site           l'app et le site, dans Chrome sur cet ordinateur, qui s'appellent
#   run.sh package        construit la version finale et son installateur, dans target/windows
#   run.sh release        la même, puis l'essaie : elle s'installe, se met à jour et se désinstalle
#   run.sh setup          refait l'installateur seul, avec l'app finale déjà construite, et l'essaie
#   run.sh sh 'commande'  une commande PowerShell
# Pour l'allumer : ssh root@pve0 qm start 210
set -euo pipefail
cd "$(dirname "$0")/.."

machine=${WINDOWS_MACHINE:-dev@10.10.0.232}
key=${WINDOWS_KEY:-$HOME/Documents/machine-windows/cle-ssh}
port=8498
link=(ssh -i "$key" -o BatchMode=yes -o ConnectTimeout=8 -o LogLevel=ERROR
	-o ControlMaster=auto -o ControlPersist=60 -o "ControlPath=${XDG_RUNTIME_DIR:-/tmp}/messagerie-windows")

# Le script passe codé : aucun guillemet à protéger.
powershell() {
	local script="\$ErrorActionPreference = 'Stop'; \$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8; $1"
	"${link[@]}" "${@:2}" "$machine" "powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $(printf %s "$script" | iconv -t UTF-16LE | base64 -w0)"
}

# Les sources et le moteur. Ce qui est compilé là-bas y reste, pour aller plus vite.
send() {
	# Une app d'essai restée ouverte empêcherait de la remplacer.
	powershell 'Get-Process | Where-Object Path -like C:\messagerie\target\* | Stop-Process -Force
New-Item -ItemType Directory -Force C:\messagerie\target\windows\engine | Out-Null
foreach ($old in "windows", "target\windows\call") { if (Test-Path C:\messagerie\$old) { Remove-Item -Recurse -Force C:\messagerie\$old } }'
	# Un fichier modifié pendant une construction y paraîtrait déjà compilé.
	[ ! -e target/windows/sent ] || find windows -type f -newer target/windows/sent -exec touch {} +
	touch target/windows/sent
	tar -cz windows android/app/src/androidTest/assets target/windows/engine/messagerie.cs target/windows/engine/messagerie_app.dll target/windows/call target/windows/messagerie-setup.exe |
		"${link[@]}" "$machine" 'tar -xzf - -C C:\messagerie'
}

build() {
	powershell "Set-Location C:\messagerie\windows; dotnet build $1 --verbosity quiet --nologo; exit \$LASTEXITCODE"
}

# Des serveurs d'essai neufs, un par port. Ils tournent ici ; la machine les voit à la même adresse.
# Chacun n'accepte que vingt inscriptions de la même adresse.
tunnels=()
serve() {
	local port
	cargo build --quiet --package messagerie-server
	data=$(mktemp -d)
	trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf "$data"' EXIT
	for port in "$@"; do
		mkdir "$data/$port"
		MESSAGERIE_DATA=$data/$port MESSAGERIE_LISTEN=127.0.0.1:$port MESSAGERIE_ACCOUNT_BYTES=$((100 << 20)) target/debug/messagerie-server >"target/windows/server-$port.log" 2>&1 &
		tunnels+=(-R "$port:127.0.0.1:$port")
	done
}

# Lance des essais à l'écran sur cette app. Il faut être dans la session ouverte : le planificateur
# de tâches y a accès. Une série après l'autre : il n'y a qu'un clavier.
watch() {
	local code=0
	powershell "\$root = 'C:\messagerie\target\windows'
Remove-Item \$root\pictures, \$root\screens.txt, \$root\screens.code -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force \$root\pictures | Out-Null
Set-Content \$root\screens.cmd @\"
@set MESSAGERIE_SERVER=http://127.0.0.1:$port
@set MESSAGERIE_APP=\$root\bin\App\\$1\Messagerie.exe
@set MESSAGERIE_PICTURES=\$root\pictures
@set failed=0
$2
@echo %failed% > \$root\screens.code
\"@
\$action = New-ScheduledTaskAction -Execute conhost.exe -Argument \"--headless cmd.exe /c \$root\screens.cmd\"
Register-ScheduledTask messagerie-screens -Force -Action \$action -Principal (New-ScheduledTaskPrincipal -UserId \$env:USERNAME -LogonType Interactive) | Out-Null
Start-ScheduledTask messagerie-screens
while (-not (Test-Path \$root\screens.code)) { Start-Sleep -Milliseconds 300 }
Get-Content \$root\screens.txt -Encoding UTF8
if (Select-String -Quiet 'Total: 0$' \$root\screens.txt) { 'Aucun essai à ce nom.'; exit 1 }
exit [int](Get-Content \$root\screens.code)" -o ControlPath=none ${tunnels[@]+"${tunnels[@]}"} || code=$?
	rm -rf target/windows/pictures
	"${link[@]}" "$machine" 'tar -cf - -C C:\messagerie\target\windows pictures' | tar -xf - -C target/windows
	return $code
}

case ${1:-} in
app)
	send
	build App
	build Screens
	;;
engine)
	"${link[@]}" "$machine" 'New-Item -ItemType Directory -Force C:\messagerie\target\windows | Out-Null'
	tar -cz -C target/windows engine-tests.exe | "${link[@]}" "$machine" 'tar -xzf - -C C:\messagerie\target\windows'
	powershell "C:\messagerie\target\windows\engine-tests.exe ${*:2}; exit \$LASTEXITCODE"
	;;
core)
	send
	build Tests
	serve $port $((port + 1))
	# Une connexion à part : le chemin vers le serveur se ferme avec elle.
	powershell "\$env:MESSAGERIE_SERVER = 'http://127.0.0.1:$port'
\$env:MESSAGERIE_SERVER_FOR_CALLS = 'http://127.0.0.1:$((port + 1))'
C:\messagerie\target\windows\bin\Tests\Debug\net10.0\Tests.exe ${*:2}; exit \$LASTEXITCODE" -o ControlPath=none "${tunnels[@]}"
	;;
screens)
	send
	app='Debug\net10.0-windows10.0.26100.0\win-x64'
	if [ -n "${TRIMMED:-}" ]; then
		powershell 'Set-Location C:\messagerie\windows; dotnet publish App -c Debug --verbosity quiet --nologo; exit $LASTEXITCODE'
		app+='\publish'
	else
		build App
	fi
	build Screens
	run='$root\bin\Screens\Debug\net10.0-windows\Screens.exe'
	ports=($port)
	parts="@$run ${*:2} >> \$root\screens.txt 2>&1 || set failed=1"
	if (($# == 1)); then
		ports=() parts=
		for test in windows/Screens/*Test.cs; do
			ports+=($((port + ${#ports[@]})))
			parts+="@set MESSAGERIE_SERVER=http://127.0.0.1:${ports[-1]}
@$run -class *.$(basename "$test" .cs) >> \$root\screens.txt 2>&1 || set failed=1
"
		done
	fi
	serve "${ports[@]}"
	watch "$app" "$parts"
	;;
site)
	send
	build App
	build Screens
	cargo build --quiet --package messagerie-server
	# Le site mène l'essai, et lance ici l'autre moitié.
	MESSAGERIE_WINDOWS=$PWD/windows/run.sh pnpm --dir web exec playwright test windows.spec.ts --trace off
	;;
half)
	# Lancé par `windows.spec.ts` : l'essai, le port du serveur, et le lien d'ami du site.
	port=$3
	tunnels=(-R "$port:127.0.0.1:$port")
	watch 'Debug\net10.0-windows10.0.26100.0\win-x64' "@set MESSAGERIE_LINK=$4
@\$root\bin\Screens\Debug\net10.0-windows\Screens.exe -method *.SiteTest.$2 >> \$root\screens.txt 2>&1 || set failed=1"
	;;
package | release | setup)
	send
	# Le nombre de changements enregistrés, comme pour Android.
	version=$(git rev-list --count HEAD)
	final='Release\net10.0-windows10.0.26100.0\win-x64\publish'
	[ "$1" = setup ] || powershell "Set-Location C:\messagerie\windows
Remove-Item C:\messagerie\target\windows\bin\App\Release -Recurse -Force -ErrorAction SilentlyContinue
dotnet publish App -c Release -p:Version=1.0.$version --verbosity quiet --nologo; exit \$LASTEXITCODE"
	if [ "$1" != setup ]; then
		rm -rf target/windows/app
		mkdir -p target/windows/app
		"${link[@]}" "$machine" "tar -cf - -C C:\messagerie\target\windows\bin\App\\$final ." | tar -xf - -C target/windows/app
	fi
	cargo run --quiet --release --package messagerie-setup --bin messagerie-pack -- \
		target/windows/messagerie-setup.exe target/windows/app "$version" target/windows/Messagerie-installer.exe
	echo "Version $version : $(du -sm target/windows/app | cut -f1) Mo installée, $(du -m target/windows/Messagerie-installer.exe | cut -f1) Mo à télécharger"
	[ "$1" != package ] || exit 0
	build Screens
	tar -cf - -C target/windows Messagerie-installer.exe | "${link[@]}" "$machine" 'tar -xf - -C C:\messagerie\target\windows'
	# Elle ne connaît que le vrai serveur, que cette machine ne doit pas pouvoir joindre.
	powershell 'if ((Resolve-DnsName messagerie.arthurp.fr).IPAddress -notcontains "127.0.0.1") { throw "messagerie.arthurp.fr doit mener ici, dans le fichier hosts" }'
	run='$root\bin\Screens\Debug\net10.0-windows\Screens.exe'
	watch "$final" "@set MESSAGERIE_INSTALLER=\$root\Messagerie-installer.exe
@$run -method *OpensOnTheWelcome >> \$root\screens.txt 2>&1 || set failed=1
@$run -class *.SetupTest ${*:2} >> \$root\screens.txt 2>&1 || set failed=1"
	;;
sh)
	powershell "$2"
	;;
*)
	sed -n '2,12s/^# \?//p' windows/run.sh
	exit 2
	;;
esac
