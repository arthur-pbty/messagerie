# Appels sous Windows : plan

**But :** appeler et répondre depuis l'app Windows, audio et visio, avec le site, Android ou un autre PC. Sonner quand la fenêtre est fermée vient au morceau suivant, avec les notifications.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`, « Appels ». Modèles : `android/.../{Calls,Media,Link}.kt`, `screens/Call.kt`, `web/src/lib/peer.ts`, et le plan `2026-12-25-android-appels.md`.

## Règles

- Le déroulement est déjà dans le moteur (`crates/app/src/calls.rs`) : Windows n'y change rien. Il exécute les `CallAct` et rapporte `MediaOpened`, `Described`, `CallLink`, `CallTold`, `MicroLost`, `CameraLost`.
- **Le son et l'image passent par WebView2**, le moteur d'Edge : présent dans Windows 11 et dans Windows 10 à jour, corrigé par Microsoft sans que l'app ait à se mettre à jour, avec la suppression d'écho et les caméras. Il n'est créé qu'au premier appel et fermé 5 s après le dernier. Le reste de l'écran d'appel est en WinUI.
- La page de l'appel est dans l'app (`App/Call/`), faite à partir de `web/src/lib/peer.ts` : une seule liaison pour le site et Windows. Elle ne connaît que deux choses : des ordres et des réponses en JSON. Elle est servie sous `https://appel.invalid`, profil privé, dossier de données à nous et vidé, aucune autre adresse permise, ni nouvelle fenêtre, ni menu, ni outils, ni téléchargement, ni SmartScreen.
- Une politique de contenu interdit tout autre script ou connexion. Rien de ce que dit l'ami n'y est écrit comme du HTML.
- Seuls le micro et la caméra sont accordés, et seulement entre `Open` et `Release`.
- Un seul son à la fois : un appel arrête l'écoute et l'enregistrement d'un vocal, et on n'en lance pas pendant un appel.
- La sonnerie est celle d'Android, jouée par Windows.

## À surveiller

- WebView2 absent ou qui s'arrête d'un coup (`ProcessFailed`) : dire « L'appel n'a pas pu passer », jamais une fenêtre vide, et l'appel suivant marche.
- Raccrocher pendant que WebView2 s'ouvre ou que Windows demande le micro : rien ne reste allumé.
- Micro refusé dans les Paramètres, absent, ou débranché en pleine conversation.
- La fenêtre fermée pendant un appel : l'appel se termine et l'ami le voit.
- Un appel qui arrive pendant une question, une photo en grand ou un vocal qu'on enregistre.

## Tâches

1. **Page de l'appel** (`web/src/call/`, compilée dans `target/windows/call/`) : `page.ts` reçoit `{do, …}` et répond `{did, …}`. Essais dans Chrome : deux pages se parlent, coupure et reprise, micro coupé, au revoir, ordre inconnu ignoré.
2. **Logique** (`Core/Calling.cs`) : `Calling.Changed(CallNow?)`, `Act(CallAct)`, derrière une interface `ICallMedia` ; une liaison par appel, `Release` pendant une ouverture, réponse en retard ignorée, phrase de chaque fin. Essais avec un faux média, puis contre le vrai serveur.
3. **WebView2** (`App/Call/CallMedia.cs`) : ouverture, permissions, fermeture, panne. Essai à l'écran avec le micro et la caméra de synthèse d'Edge, l'autre côté étant une vraie page du site.
4. **Écrans** : « Appeler » et « Visio » dans la discussion, appel entrant, appel audio et visio, barre repliée, « Rappeler » dans les bulles d'appel, sonnerie. Clavier et lecteur d'écran.
5. **Fin** : un appel entre l'app et le site ; images (clair, sombre, grandes lettres, contraste) ; une relecture ; tous les essais ; `docs/decisions/2026-12-26-windows-appels.md` ; fusion locale ; mémoire.
