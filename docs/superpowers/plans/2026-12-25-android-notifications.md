# Android : notifications et sonnerie app fermée

> Morceau 10. Exécuté dans la session, une relecture à la fin.

**But :** l'app Android prévient d'un message et sonne pour un appel, même fermée ou
téléphone verrouillé.

**Comment :** le serveur ne change pas. L'app s'abonne chez Google comme un navigateur,
avec la clé de notre serveur : ni compte Firebase, ni bibliothèque de Google. Le réveil est
vide. L'app ouvre alors son moteur quelques secondes, reçoit et déchiffre elle-même, puis
prévient.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`

## Contraintes
- Google n'apprend que l'heure. Rien de déchiffré ne quitte le téléphone.
- La notification dit qui écrit et quoi ; écran verrouillé, « Nouveau message » seulement
  si la personne a choisi de cacher ses notifications sensibles.
- Téléphone verrouillé, on peut répondre à un appel, jamais voir une discussion.
- Rien n'est abonné sans l'accord de la personne.

## À surveiller
- Réveil sans réseau, ou plus long que les dix secondes d'Android : prévenir sans détail.
- Un message lu sur un autre appareil : sa notification s'en va.
- L'appel s'arrête avant qu'on réponde : la sonnerie aussi.
- Déconnexion : plus aucune notification.
- Google absent du téléphone : le dire, ne rien casser.

## Tâches
- [ ] 1. Moteur : `wake(patience)`, `push_key()`, `subscribe(endpoint)`, `unsubscribe()`,
  essayés contre le vrai serveur (message, appel, sans réseau).
- [ ] 2. L'abonnement (`Push.kt`), le réveil, l'accord de la personne : offre sur l'accueil,
  réglage dans « Mon compte ».
- [ ] 3. Les notifications de messages (`Notices.kt`).
- [ ] 4. L'appel entrant : service, sonnerie, écran au-dessus du verrou (`CallActivity`).
- [ ] 5. Un vrai aller-retour par Google sur l'émulateur ; relecture ; essais ; décisions ;
  fusion locale.
