# Décisions du morceau 6 : mise en service

Ce qui a été choisi en codant, en plus du
[plan](../superpowers/plans/2026-12-25-mise-en-service.md), et ce que cela coûte si
c'est une erreur.

## Notifications

- Le service de Google, Mozilla, Apple ou Microsoft ne reçoit rien d'autre qu'un
  réveil, toujours le même, message ou appel. L'app demande ensuite pourquoi à notre
  serveur, avec un secret que ce service n'a pas. *Coût : une notification tardive
  d'appel devient « Nouveau message ».*
- La notification dit « Nouveau message » ou « Appel entrant », jamais de qui. *Coût :
  il faut ouvrir l'app pour le savoir.*
- L'appareil où l'app est déjà ouverte est réveillé aussi, et se tait. *Coût : quelques
  envois en trop.*
- Au plus un envoi par seconde et par appareil. *Coût : rien.*

## Appels

- Une sonnerie de plus de 24 heures est ignorée. L'heure est dans le signal scellé.
  *Coût : un serveur piraté peut refaire sonner un appel du jour, sans rien entendre.*
- L'accès au relais est le même toute la journée pour un compte, pour que ses limites
  comptent. Il vaut un à deux jours, et non une heure comme prévu : le relais couperait un
  appel dont l'accès expire. *Coût : un accès volé sert jusque-là.*
- Un compte sans ami n'a pas de relais. *Coût : rien.*
- Le relais n'écrit aucun journal : il noterait les adresses et les heures. *Coût : une
  panne est plus dure à comprendre.*

## Comptes

- Changer de mot de passe déconnecte tous les autres appareils. *Coût : s'y reconnecter.
  Si le disque de l'appareil est plein à cet instant, il faut aussi s'y reconnecter.*
- N'importe qui peut créer un compte, comme demandé. *Coût : un inconnu peut prendre de
  la place, voir plus bas.*

## Serveur

- Les fichiers laissent toujours 2 Go libres : les messages et les connexions passent
  encore. *Coût : quelqu'un de décidé, avec plusieurs comptes, peut quand même empêcher
  les autres d'envoyer des photos, jusqu'à ce qu'on efface ses comptes.*
- Un fichier que son auteur a effacé pour lui ne compte plus dans sa place, même si son
  ami le garde. *Coût : le même. Le compter bloquerait pour toujours quelqu'un qui ne
  garde ses messages qu'un mois, sans rien à effacer.*
- Quatre attentes de nouveautés au plus par appareil. *Coût : rien.*
- Seule l'adresse du proxy est crue quand elle annonce celle d'un visiteur. *Coût : à
  changer si le proxy change d'adresse.*

## Alertes des bibliothèques

`cargo audit` en connaît quatre, notées dans `.cargo/audit.toml`. Aucune ne touche ce
programme : `libcrux-kem` n'est jamais compilé ; celle de `curve25519-dalek` ne concerne
que l'AVX-512 ; celle de `crypto-bigint` ne concernerait que la clé des notifications, qui
ne protège aucun message. *Coût : à revoir à chaque mise à jour.*

## Installation

- Le site n'est joignable que depuis la maison et le VPN tant que l'ouverture à Internet
  n'est pas décidée. *Coût : les amis ne peuvent pas encore s'en servir.*
- Le relais suit un nom DynDNS, relu toutes les cinq minutes. *Coût : quelques minutes
  sans appels entre deux réseaux quand la box change d'adresse.*
- Le relais attend le réseau de la machine : il abandonnait au démarrage. Et il écrivait
  dans le journal du système malgré son réglage : il faut trois lignes, pas une.
- Essayé sur la vraie installation : message, photo, visio par le relais, redémarrage,
  adresses de la maison refusées par le relais, sauvegarde restaurée. Pas encore essayé :
  deux vrais téléphones, deux réseaux, une vraie notification reçue.

## Corrigé après la relecture de sécurité

- L'accès au relais, demandé en boucle, donnait chaque fois une nouvelle limite.
- Rien n'empêchait les fichiers de remplir le disque.
- Changer de mot de passe laissait connecté qui connaissait l'ancien.
- Un appareil pouvait ouvrir des milliers d'attentes.
- Le service de notification pouvait demander pourquoi il réveillait.
- Le navigateur n'était pas obligé de rester en HTTPS.
- Un appareil de la maison pouvait s'inventer une adresse.
- Le relais aurait noté les adresses.
