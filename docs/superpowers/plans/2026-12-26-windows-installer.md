# Windows, prévenir et installer : plan

**But :** être prévenu d'un message ou d'un appel fenêtre fermée, se connecter avec son téléphone, et installer l'app puis ses mises à jour en deux clics. C'est le dernier morceau de l'app Windows.

**Conception :** `docs/superpowers/specs/2026-12-22-messagerie-design.md`. Modèles : `android/.../{Notices,Alerts,screens/AlertsChoice,screens/Arrivals}.kt`, `android/publish.sh`, `web/src/parts/AndroidApp.svelte`, et les décisions `2026-12-25-android-notifications.md` et `2026-12-26-android-installer.md`.

## Règles

- **Un seul réglage**, comme sur Android : « Me prévenir ». Proposé sur l'accueil, avec « Plus tard ». Accepté, l'app s'ouvre avec Windows, cachée, et fermer la fenêtre la laisse à côté de l'heure ; de là, « Ouvrir » et « Quitter ». Refusé, fermer la fenêtre ferme l'app, comme aujourd'hui.
- **La notification dit qui, et combien, jamais quoi.** Windows range les notifications en clair sur le disque, alors que les messages y sont chiffrés.
- Lu, effacé, compte parti : la notification s'en va. Devant l'app, rien ne s'affiche.
- Un appel fenêtre fermée : une notification d'appel, avec « Répondre » et « Refuser », et notre sonnerie. Elle disparaît dès que ça ne sonne plus.
- « Ne pas déranger » de Windows est respecté : ni bulle ni sonnerie.
- L'installateur ne demande jamais les droits d'administrateur et n'apporte rien d'autre que l'app. Il est écrit en Rust, construit depuis Linux comme le moteur : aucun outil à télécharger.
- **Une mise à jour est signée par la clé d'Arthur, celle d'Android.** L'app ne connaît que la clé publique, et refuse ce qui n'est pas signé, ce qui est abîmé et ce qui est plus ancien. Un serveur piraté ne peut donc pas remplacer l'app.
- Remplacer l'app se fait en entier ou pas du tout : l'ancienne reste si quoi que ce soit échoue.
- Jamais de clé dans le dépôt. Les essais ont la leur, fabriquée sur place.

## À surveiller

- Windows ferme la session pendant que l'app est cachée : rien ne doit la retenir.
- Notifications coupées dans Windows : le dire, avec un bouton vers ses réglages.
- L'app installée pendant qu'elle est ouverte, ou deux installations à la fois.
- Disque plein, antivirus qui tient un fichier, coupure pendant une mise à jour.
- Une notification touchée alors que l'app est fermée.

## Tâches

1. **Prévenir, la logique** (`Core/Notices.cs`) : à chaque nouvelle, `Tell(id, nom, combien, bruit)` ou `Quiet(id)`. Essais : un message, trois, lu ici, lu ailleurs, effacé, ami retiré, à soi, app devant, réglage coupé, réseau perdu puis revenu, nom changé.
2. **Prévenir, Windows** (`App/Alerts.cs`, `App/Tray.cs`) : notifications, clic qui ouvre la bonne discussion, app cachée, icône, ouverture avec Windows, réglage dans « Mon compte » et sur l'accueil. Essais à l'écran avec de vraies notifications.
3. **Sonner fenêtre fermée** : répondre et refuser depuis la notification, appel manqué, appel pris ailleurs.
4. **Se connecter avec son téléphone** (`Screens/ArrivalPage`) : le code QR sur l'écran de connexion, refait quand il expire. Essai avec un autre appareil qui le lit.
5. **Alléger** : ne garder de .NET que ce qui sert. Toute la série à l'écran doit passer sur l'app allégée, qui ne diffère de la vraie que par son serveur et son dossier.
6. **Installer** (`crates/setup`) : installer, remplacer, désinstaller en gardant ou non ses messages ; menu Démarrer, « Applications installées ». Essais sur la machine Windows, dont l'app ouverte et le disque plein.
7. **Mettre à jour** (`Core/Updates.cs`, `windows/publish.sh`) : annonce signée, regardée une fois par jour ; bandeau « Mettre à jour » ; l'app se ferme, change et se rouvre. Essais : mauvaise clé, fichier abîmé, version plus ancienne, coupure.
8. **Le site** : proposer l'app à un ordinateur Windows, avec ce que Windows affichera et quoi répondre. Le serveur sert `/windows`.
9. **WebView2 absent** : le dire au premier appel, avec un lien vers Microsoft.
10. **Fin** : une relecture ; tous les essais ; images (clair, sombre, grandes lettres, contraste) ; `docs/decisions/2026-12-26-windows-installer.md` ; `README.md` ; fusion locale ; mémoire. Puis la mise en ligne.

## Limite connue d'avance

L'app n'aura pas de certificat payant : à la première installation, Windows affichera « Windows a protégé votre ordinateur », et il faudra toucher « Informations complémentaires » puis « Exécuter quand même ». Les mises à jour n'afficheront rien. Un PC où « Contrôle intelligent des applications » est activé refusera l'app. Pour l'éviter : le Microsoft Store ou un certificat, au choix d'Arthur, plus tard.
