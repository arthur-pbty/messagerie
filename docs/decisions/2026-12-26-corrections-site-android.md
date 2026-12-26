# Corrections du site et d'Android, trouvées en faisant l'app Windows

Les trois apps partagent leurs règles, mais pas leurs écrans. Ce que les relectures de l'app
Windows ont trouvé a donc été cherché dans les deux autres.

| Défaut | Site | Android |
|---|---|---|
| Un message reçu sous l'écran d'appel se marquait « Lu » | corrigé | corrigé |
| « Appliquer » se fiait à une durée peut-être changée ailleurs : 30 jours, plus long que 7, effaçait sans prévenir si un autre appareil gardait tout | corrigé | corrigé |
| « Montrer quand je lis » : deux refus de suite, ou une relecture au même instant, montraient l'inverse de ce que garde le serveur | n'existe pas | corrigé |
| En grandes lettres, un nom très long prenait un tiers de l'écran et cachait les messages | pas cherché | corrigé |
| Une panne passagère à l'ouverture proposait de tout effacer | n'existe pas | corrigé avec la base Windows |
| Raccrocher juste après avoir répondu laissait sonner l'ami | corrigé avec l'app Windows | corrigé, même moteur |

## Choix

- Un appel qui sonne ne cache pas la discussion : ce qui arrive alors est lu.
- « Appliquer » relit toujours la durée avant d'agir. *Coût : un aller-retour de plus, et sans
  réseau il dit la panne au lieu d'essayer.*
- Dans la discussion, le nom tient sur deux lignes au plus ; il est entier dans la fiche.

## Leçon

Pendant une simple pause (`Thread.sleep`), l'app Android d'essai n'avance pas : un essai qui
attend « que rien ne se passe » doit regarder l'écran en même temps, sinon il réussit toujours.
