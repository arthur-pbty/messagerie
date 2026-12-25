# Connecter un appareil par QR code

> Morceau 11. Exécuté dans la session, une relecture à la fin.

**But :** un nouvel appareil montre un QR code ; un téléphone Android déjà connecté le
scanne, demande le mot de passe, et le nouvel appareil est connecté. Ni ID ni mot de passe
à taper sur le nouvel appareil.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`

## Comment
1. Le nouvel appareil (site ou Android) crée ses clés, plus une clé HPKE et un secret de
   retrait, tous à usage unique. Il ouvre chez le serveur une case de 5 minutes, nommée par
   l'empreinte du secret de retrait.
2. Le QR contient : numéro et clé publique de l'appareil, clé HPKE publique, nom de la case,
   nom de l'appareil. **Ce n'est pas un lien** : seul le scanner de l'app le comprend.
3. Le téléphone le lit, montre le nom de l'appareil et un avertissement, demande le mot de
   passe, ouvre le coffre, signe le certificat, et scelle nom, clés de compte et certificat
   pour la clé HPKE.
4. Le serveur, en une fois : vérifie le ticket, ajoute l'appareil, met jeton et colis dans
   la case. Sans case ouverte, rien n'est ajouté.
5. Le nouvel appareil retire le colis avec son secret, le vérifie, et entre.

## Contraintes
- Le mot de passe reste obligatoire : un téléphone volé et déverrouillé n'ajoute rien.
- La clé HPKE publique n'est jamais envoyée au serveur : il ne peut ni lire ni fabriquer un
  colis. Qui photographie le QR ne peut pas retirer le jeton.
- Une réponse perdue se redemande : la case garde le colis jusqu'à son heure.
- Aucune bibliothèque de Google pour scanner : l'image vient de WebRTC, déjà là, et la
  lecture se fait dans le moteur Rust.

## À surveiller
- QR d'autre chose, ou lien d'ami : le dire.
- Case expirée pendant la saisie : proposer d'en refaire un.
- Caméra refusée ; app quittée pendant le scan : la caméra se ferme.
- Même QR scanné deux fois.
- Le certificat reçu ne correspond pas aux clés de l'appareil : refuser.

## Tâches
- [x] 1. `proto` et serveur : `POST /v1/arrivals`, `/v1/arrivals/accept`,
  `/v1/arrivals/collect`.
- [x] 2. Noyau : `Arrival::open/shown/collect`, `Client::read_arrival/welcome`.
- [x] 3. Site : « Me connecter avec mon téléphone » sur l'écran de connexion.
- [x] 4. Android, nouvel appareil : le même écran.
- [x] 5. Android, téléphone : scanner, avertissement, mot de passe.
- [ ] 6. Essai app ↔ site, relecture, décisions, fusion locale.
