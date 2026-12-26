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
- Ouverte cachée avec la session, l'app attend dix secondes au plus que les notifications
  soient prêtes. Ce que le bureau n'a pas pu montrer est gardé, et montré quand il revient.
  *Coût : dix secondes de retard là où le service ne s'ouvre qu'à la première notification.*
- En se fermant, l'app retire ses notifications : plus personne ne pourrait les ouvrir. *Coût :
  arrêtée d'un coup, elle les laisse dans la liste du bureau.*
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
- Essayée sans être installée, elle ne propose pas de prévenir : son fichier peut disparaître,
  et la promesse avec. *Coût : il faut l'installer pour être prévenu.*
- Coupée dans les réglages du bureau, l'ouverture avec la session le reste. *Coût : l'app dit
  encore qu'elle prévient.*
- Rien n'est proposé à une app posée par un paquet du système. Elle ne se met pas à jour non plus.
- Désinstaller est dans « Mon compte » et dans le menu de l'app sur le bureau. Les messages
  restent, sauf si on coche la case. *Coût : effacée ainsi, l'app reste dans « Tes appareils »
  jusqu'à ce qu'on l'y déconnecte.*

## Mettre à jour

- **La nouvelle version doit démarrer avant de prendre la place de l'ancienne** : on lui demande
  son numéro, dix secondes au plus. Trop récente pour ce système, l'ancienne reste et le dit. *Coût : rien.*
- Elle remplace l'ancienne d'un coup, puis l'app se ferme et devient la nouvelle.

## Se connecter

- L'app montre un QR code qu'un téléphone déjà connecté vise. Il tient entier dans la fenêtre à
  sa taille d'origine. *Coût : aucun ordinateur ne lit celui d'un autre.*

## Relecture

Un relecteur a trouvé 1 défaut grave, 3 importants et 9 petits, tous corrigés. Le grave : dans
un dossier personnel atteint par un lien, l'app installée se relançait sans fin. Les essais du
site ont ajouté le leur : le serveur répondait par la page d'accueil à la place d'une app
absente, et le site l'aurait proposée avant qu'elle soit publiée.

Sans essai automatique : l'ancienne app qui refuse de se fermer pendant l'installation, la
désinstallation demandée pendant que l'app s'ouvre, la mise à jour finie juste après la
fermeture, et un vrai bureau KDE ou GNOME.

La limite de 800 Ko du premier chargement du site est presque atteinte.
