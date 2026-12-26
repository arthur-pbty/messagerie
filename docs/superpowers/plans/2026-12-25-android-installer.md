# Android : prendre une photo, partager, installer

> Morceau 12. Exécuté dans la session, une relecture à la fin.

**But :** envoyer une photo prise sur le moment, envoyer vers un ami depuis n'importe quelle
app, et une app finale que la famille installe depuis le site et qui dit quand se mettre à
jour.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`

## Comment
1. **Prendre une photo, filmer.** Deux choix de plus dans le menu « + ». L'app photo du
   téléphone fait l'image dans un dossier privé, prêté par un `FileProvider` le temps de la
   prise ; elle rejoint ensuite les photos choisies, et le fichier prêté est effacé.
2. **Partager vers Messagerie.** Texte, lien, photos, vidéos, fichiers. L'écran « À qui
   l'envoyer ? » montre les amis ; en choisir un ouvre la discussion avec tout prêt, sans
   rien envoyer. Les noms des amis ne sont pas donnés à Android.
3. **L'app finale.** Un seul fichier pour tous les téléphones ARM, bibliothèques compressées,
   servi par le site à `/android/messagerie.apk`. L'écran d'accueil du site le propose sur un
   téléphone Android.
4. **Les mises à jour.** Le site dit la dernière version (`/android/version.txt`) ; l'app la
   regarde une fois par jour en s'ouvrant, et propose de la télécharger. Android refuse de
   lui-même un fichier qui n'a pas la même signature.
5. **Les liens d'ami** s'ouvrent dans l'app sans demander : `/.well-known/assetlinks.json`,
   avec l'empreinte de la clé de signature.

## Contraintes
- Une autre app peut envoyer n'importe quoi : seules les adresses `content://` d'une autre
  app sont lues, jamais un chemin, jamais notre propre dossier.
- L'essai de l'app finale ne touche pas au vrai serveur.
- **La clé de signature est à Arthur** : la créer se fait avec son accord, et elle va dans
  Vaultwarden. La perdre oblige tout le monde à réinstaller et à se reconnecter.

## À surveiller
- Caméra refusée, ou aucune app photo.
- App fermée par Android pendant qu'on prend la photo : elle doit revenir dans la discussion.
- Partage alors que personne n'est connecté, qu'il n'y a pas d'ami, ou pendant que le code
  de secours attend d'être noté.
- Partage rejoué depuis les apps récentes.
- Plus de fichiers que permis, fichier trop lourd, fichier disparu.
- Pas de `version.txt` sur le serveur : ne rien dire.

## Tâches
- [x] 1. Prendre une photo, filmer.
- [x] 2. Partager vers Messagerie.
- [x] 3. App finale : taille, essai de bout en bout avec R8.
- [x] 4. Site : proposer l'app ; serveur : `version.txt` ; app : bandeau de mise à jour.
- [x] 5. Clé de signature et `assetlinks.json` (accord d'Arthur le 2026-12-26). Version 128 en ligne.
- [x] 6. Relecture, décisions, fusion locale.
