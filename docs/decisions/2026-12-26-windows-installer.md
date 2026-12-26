# App Windows : prévenir, installer et mettre à jour

Choix faits en codant
[le plan](../superpowers/plans/2026-12-26-windows-installer.md), avec ce qu'ils coûtent.

## Prévenir

- Fermer la fenêtre laisse l'app près de l'heure, d'où elle prévient et sonne. « Quitter »,
  dans le menu de l'icône, l'arrête pour de bon. *Coût : l'app reste en mémoire.*
- Une notification dit de qui vient le message, jamais ce qu'il dit : Windows les garde et les
  montre sur l'écran verrouillé. *Coût : il faut ouvrir l'app pour lire.*
- Un seul réglage, « Me prévenir », ouvre aussi l'app avec Windows. Il s'efface avec le compte.
  *Coût : on ne peut pas avoir l'un sans l'autre.*
- L'appel sonne par Windows quand la fenêtre est fermée : « Ne pas déranger » le fait taire.
  *Coût : un appel peut passer inaperçu, comme voulu.*
- Fermer la fenêtre raccroche, mais ne refuse pas l'appel qui sonne. *Coût : rien.*
- Pas de nombre de messages sur l'icône. *Coût : il faut ouvrir pour savoir combien.*
- Si on coupe l'ouverture avec Windows depuis le Gestionnaire des tâches, l'app ne le dit pas.
  *Coût : elle ne prévient plus après un redémarrage, jusqu'à ce qu'on l'ouvre.*

## Installer

- **Un installateur à nous, petit programme en Rust suivi de l'app compressée.** Ceux qui
  existent auraient demandé un outil de plus, pour copier un dossier. *Coût : un millier de lignes à
  tenir.*
- L'app s'installe pour la personne seule, sans droits d'administrateur. *Coût : chaque compte
  de l'ordinateur installe la sienne.*
- **Elle arrive entière ou pas du tout.** Elle se déplie à côté, puis prend la place de
  l'ancienne d'un coup. Le courant coupé juste là, l'ancienne revient à l'ouverture de Windows.
  *Coût : il faut la place de deux apps pendant l'installation.*
- Désinstaller garde les messages, sauf si on coche la case. *Coût : ils restent sur le disque
  de qui ne la coche pas.*
- L'app finale n'emporte que ce qui sert : 97 Mo au lieu de 186. *Coût : le code qui cherche
  ses propres morceaux par leur nom ne marche plus. Le nôtre n'en a pas, et la construction
  s'arrête s'il en vient.*
- **Pas de signature reconnue par Windows.** À la première installation, il prévient que l'app
  est inconnue ; le site dit quoi cliquer. *Coût : un avertissement qui fait peur, et un
  Windows 11 dont le « Contrôle intelligent des applications » est actif la refuse. Passer par
  le Microsoft Store, ou acheter un certificat, l'éviterait.*

## Mettre à jour

- **L'annonce est signée par la clé d'Arthur, qui n'est pas sur le serveur.** Quelqu'un qui
  prendrait le serveur ne pourrait pas remplacer l'app. C'est la clé de l'app Android ; ce qui
  est signé dit « pour Windows », et l'une ne peut pas passer pour l'autre. *Coût : la clé
  perdue, tout le monde réinstalle.*
- La signature, la taille et l'empreinte se vérifient dans le moteur, avant que le fichier
  porte son nom. Une version plus ancienne n'est jamais proposée. *Coût : rien.*
- L'app regarde en s'ouvrant, puis toutes les heures. Le plan disait une fois par jour, mais
  le réseau manque souvent quand Windows vient de s'ouvrir. *Coût : une petite demande par
  heure.*
- Elle propose, et n'installe jamais seule. Elle attend la fin d'un appel. *Coût : une version
  peut rester ancienne chez qui ne clique pas.*

## Trouvé en chemin

- Raccrocher juste après avoir répondu laissait l'ami dans l'appel. Corrigé dans le moteur et
  sur le site ; Android le recevra à sa prochaine version.
- Une fenêtre cachée gardait le clavier : on aurait pu écrire dans l'app sans la voir.

## Essais

- L'installateur, pour de vrai : installer, mettre à jour l'app ouverte, réinstaller, refuser
  une version plus ancienne, désinstaller avec et sans les messages, fichier coupé, app qui
  refuse de se fermer, coupure en plein remplacement.
- Une mise à jour proposée, abîmée en route, puis lancée.
- L'app allégée passe tous les essais à l'écran.
