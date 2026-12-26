# App Linux : prévenir, installer et mettre à jour

Choix faits en codant [le plan](../superpowers/plans/2026-12-26-linux-installer.md), avec ce
qu'ils coûtent. Ce qui est comme sous Windows est dans
[ses décisions](2026-12-26-windows-installer.md).

## Prévenir

- L'app parle elle-même au service de notifications du bureau. *Coût : un fichier à tenir.
  L'outil de GTK ne sait ni remplacer une notification sans bruit, ni retirer celle d'un
  message lu ailleurs.*
- L'icône à côté de l'heure n'existe que sur les bureaux qui en ont la place. Sur GNOME,
  relancer l'app montre la fenêtre et « Quitter l'app » est dans « Mon compte ». *Coût : une
  app cachée que rien ne montre ; la phrase qui suit « Me prévenir » le dit.*
- Ouverte cachée avec la session, l'app attend le bureau dix secondes au plus avant de lire ses
  messages : ils seraient lus sans être annoncés. *Coût : quelques secondes de retard.*
- Cachée sans personne à prévenir, elle se montre. *Coût : une fenêtre que personne n'a demandée,
  plutôt qu'un programme invisible.*

## Installer

- **Un seul programme, qui s'installe lui-même**, dans le dossier de la personne. Un paquet par
  système en aurait fait trois ou quatre à tenir ; Flatpak, un magasin de plus. *Coût : il faut
  un système récent, avec GTK 4.18 et libadwaita 1.7. L'app ne les emporte pas.*
- Il se télécharge dans une archive : un navigateur enlève sinon le droit de le lancer. *Coût :
  un geste de plus.*
- Lancé d'ailleurs que de sa place, il propose de s'installer, et marche si on refuse. *Coût :
  il le redemande à chaque fois.* Déjà installé, il ouvre l'app installée.
- Rien n'est proposé à une app posée par un paquet du système. Elle ne se met pas à jour non plus.
- Désinstaller est dans « Mon compte » et dans le menu de l'app sur le bureau. Les messages
  restent, sauf si on coche la case. *Coût : effacée ainsi, l'app reste dans « Tes appareils »
  jusqu'à ce qu'on l'y déconnecte.*

## Mettre à jour

- **La nouvelle version doit démarrer avant de prendre la place de l'ancienne** : on lui demande
  son numéro. Trop récente pour ce système, l'ancienne reste et le dit. *Coût : rien.*
- Elle remplace l'ancienne d'un coup, puis l'app se ferme et devient la nouvelle.

## Se connecter

- L'app montre un QR code qu'un téléphone déjà connecté vise. Il tient entier dans la fenêtre à
  sa taille d'origine. *Coût : aucun ordinateur ne lit celui d'un autre.*
