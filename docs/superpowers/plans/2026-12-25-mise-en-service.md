# Mise en service : plan du morceau 6

> **Pour l'exécutant :** superpowers:executing-plans, tâche par tâche. Essai rouge avant le code.

**But :** la famille et les amis se servent de l'app web, chez Arthur, et sont prévenus même app fermée.

**Architecture :** un programme et un fichier de données dans un LXC neuf, derrière Caddy, avec coturn à côté. Le serveur réveille les navigateurs par leurs services de notification, sans rien leur dire d'autre que « il y a du nouveau ».

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`

## Règles

- Le service de notification (Google, Mozilla, Apple, Microsoft) ne reçoit ni nom, ni contenu, ni s'il s'agit d'un appel. L'app le demande à notre serveur en se réveillant.
- Le serveur n'appelle que ces quatre services : l'adresse d'un abonnement vient d'une app, elle ne doit pas pouvoir viser le réseau de la maison.
- La permission n'est demandée qu'après un geste de la personne.
- Le relais ne laisse atteindre aucune adresse privée, et n'accepte que les mots de passe d'une heure donnés par le serveur.
- Aucune adresse du réseau ni secret dans ce dépôt : ils vont dans la doc du homelab, et les secrets sur la machine seulement.
- Rien n'est annoncé en service avant un essai depuis l'extérieur.

## À surveiller

- Un abonnement mort (404 ou 410) est effacé ; une panne du service ne ralentit pas l'envoi des messages.
- App ouverte et visible : pas de notification en double.
- iPhone : les notifications n'existent que si le site est ajouté à l'écran d'accueil. L'app le dit.
- Déconnecter un appareil ou supprimer le compte efface son abonnement.
- Une mise à jour du site ne laisse pas une vieille version dans un onglet.

### Tâche 1 : notifications, serveur

`crates/server/src/push.rs`, `routes/push.rs`, `migrations/0005_push.sql`, `crates/server/tests/push.rs`.

- Clé VAPID (P-256, `p256` déjà présent dans `Cargo.lock`) créée au premier démarrage, dans `secrets`.
- `GET /v1/push/key`, `POST /v1/push` (abonner cet appareil), `DELETE /v1/push`, `POST /v1/push/why` (`message` ou `call`, d'après l'abonnement).
- Envoi vide, `TTL` d'un jour pour un message et de 45 secondes pour un appel, `Urgency: high`. Pas d'envoi à l'appareil qui a écrit, ni à celui qui attend déjà les nouveautés. Un envoi au plus par appareil toutes les 10 secondes pour les messages.
- Client HTTPS : `ureq` avec `rustls`. Seule nouvelle dépendance.

### Tâche 2 : notifications et installation, app web

- `web/public/manifest.webmanifest`, icônes, `web/src/push-worker.ts` : montre « Nouveau message » ou « Appel entrant », rouvre l'app au toucher. Il ne garde aucune page en réserve.
- Mon compte : « Me prévenir sur cet appareil ». Une proposition, une seule fois, après le premier ami.
- Parcours Playwright avec un faux service de notification.

### Tâche 3 : relais et installation

- `deploy/messagerie.service`, `deploy/messagerie.conf`, `deploy/turnserver.conf`, sur le modèle de Vigie.
- coturn : `use-auth-secret`, `no-cli`, `no-tcp-relay`, `denied-peer-ip` pour toutes les plages privées IPv4 et IPv6, plage de ports courte, quotas.
- Essai : le relais refuse une adresse privée.

### Tâche 4 : relecture de sécurité

Du projet entier : ce que voit le serveur, limites d'essais, en-têtes, bibliothèques (`ring` rejouable notamment), journaux, relais, notifications. Une relecture, une passe de corrections.

### Tâche 5 : installation chez Arthur

LXC neuf, Caddy, DNS, correctifs automatiques, sonde dans Vigie, sauvegarde de nuit et restauration essayée, fiche dans la doc du homelab. Arthur choisit l'adresse et ouvre les ports du relais sur la Livebox.

### Tâche 6 : finir

Essai depuis l'extérieur avec deux vrais appareils, décisions, README, fusion en local.
