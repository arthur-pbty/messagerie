# Appels sur Android : plan

**But :** appeler et répondre depuis l'app Android, audio et visio, avec le site ou une autre app, comme sur le site. Sonner quand l'app est fermée vient au morceau suivant, avec les notifications.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`, « Appels ». Modèle : `web/src/lib/{call.svelte,peer}.ts` et le plan `2026-12-24-appels.md`.

## Règles

- Le déroulement d'un appel (sonnerie, réponses croisées, délais, coupures, ligne laissée) est écrit une fois, dans `crates/app/src/calls.rs`. Android, Windows et iPhone s'en servent tel quel. Il ne touche ni au réseau, ni au micro : il reçoit ce qui arrive (`Event`) et l'heure, et rend ce qu'il faut faire (`Do`). Les essais du site sont repris un par un.
- Mêmes délais que le site : 45 s de sonnerie, 20 s de connexion, 30 s pour retrouver le réseau, un essai toutes les 5 s, 4 s pour lire la fin, sonnerie de moins de 24 h.
- La liaison : `io.github.webrtc-sdk:android:150.7871.10` (licence BSD), le WebRTC de Google compilé. Même offre que le site : un son, une image, un canal n° 0 négocié d'avance, 1,5 Mbit/s d'image au plus, 2 s de recherche d'adresses.
- Le son sort par l'écouteur en audio, par le haut-parleur en visio, et par le casque s'il y en a un. Un bouton change de sortie.
- L'appel continue hors de l'app : un service visible, avec une notification qui raccroche.

## À surveiller

- L'appel de téléphone ordinaire qui arrive pendant le nôtre : le son revient ensuite, ou l'appel se termine, mais le micro ne reste jamais ouvert pour rien.
- Autorisation du micro refusée une fois pour toutes : dire où aller.
- Raccrocher pendant qu'Android demande l'autorisation : l'ami est prévenu, rien ne reste allumé.
- L'écran tourne, ou Android ferme l'écran, pendant l'appel : il continue.
- L'app est tuée pendant l'appel : l'ami le voit, et la ligne de l'appel s'écrit à la réouverture.

## Tâches

1. **Déroulement** (`crates/app/src/calls.rs`) : `Calls::on(now, Event) -> Vec<Do>`, `Calls::next() -> Option<u64>` (le prochain réveil), `CallNow` pour l'écran. Essais : ceux de `web/tests/core/call.test.ts`, avec une fausse horloge et de faux réseaux.
2. **Moteur** (`crates/app/src/line.rs`) : `Engine::{call, answer, decline, hang_up, dismiss_call, toggle_micro, toggle_camera, switch_camera}` et ce que l'app raconte en retour ; `Listener::{call, act}` ; signaux dans l'ordre ; ligne d'un appel interrompu écrite à la réouverture ; ami retiré ou compte quitté : l'appel finit. Essais contre le vrai serveur.
3. **Liaison** (`Peer.kt`, `Phone.kt`) : WebRTC, micro, caméras, sorties du son. Essais : deux vraies liaisons sur le téléphone virtuel, avec sa caméra de synthèse.
4. **Écrans** : boutons « Appeler » et « Visio », appel entrant, appel, barre repliée, lignes d'appel avec « Rappeler », sonnerie, écran éteint à l'oreille, service et notification.
5. **Fin** : un appel entre l'app et le site ; images de chaque écran ; une relecture ; `docs/decisions/2026-12-25-android-appels.md` ; fusion locale.
