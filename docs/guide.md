# Evoli 0.2   /   Votre premier relevé

**Essayez d’abord EvoliDemo.app.** Les soldes de démonstration sont fictifs. Vous pouvez les modifier et tester les projections sans ouvrir de base personnelle. La démo oublie les saisies à la fermeture. Un export demandé explicitement crée bien un fichier.


## Le tour en deux minutes

1. Dans **Vue d’ensemble**, utilisez les flèches pour remonter d’un relevé. Les actifs, la disponibilité, les variations et les paliers suivent la date affichée. Cliquez sur **Revenir au présent**.
2. Ouvrez **Relevé du mois**. Saisissez un montant par compte ou cliquez sur le solde précédent pour le confirmer. La touche Entrée passe à la ligne suivante. Un point vert indique qu’un montant est renseigné. Une bordure orange signale un écart inhabituel.
3. Dans **Évolution**, choisissez deux dates. Une hausse de solde peut venir d’un versement. Evoli affiche un gain uniquement si les flux nécessaires sont renseignés. Les mois sans observation complète sont reliés en pointillés sur la vue d’ensemble.
4. Dans **Simulations**, changez la dépense initiale, l’effort mensuel et la durée. Mémorisez une variante, puis comparez-la à une autre. Le bouton **Simuler les trajectoires** calcule les percentiles de la référence.
5. Dans **Réglages**, essayez les quatre ambiances. Le raccourci Maj + Cmd + H masque l’écran. Le verrou macOS est distinct et facultatif.


## Avant de passer aux données personnelles

**Evoli.app enregistre sa base dans `~/Library/Application Support/Evoli`.** L’application crée une copie avant chaque ouverture et interrompt le démarrage si la copie échoue. Les trente sauvegardes les plus récentes tournent au fil des ouvertures.

Le verrou macOS protège l’accès à l’interface. La base et ses sauvegardes automatiques sont chiffrées. Sauvegardez séparément la clé du Trousseau décrite dans le README. Les exports PDF, Excel et CSV restent en clair. Les rappels sont facultatifs. Aucun compte en ligne, service IA, suivi publicitaire ou connexion bancaire n’est requis.

## Reprendre plusieurs années

**Créez une seule fois les comptes** dans Comptes, Immobilier ou Créances. Donnez à chacun une date d’ouverture au plus tard égale à son premier relevé. Si la date est inconnue, prenez la première observation comme début du suivi. N’ajoutez aucun montant de départ si le fichier en contient déjà un.

Dans **Données → Relevés**, choisissez un fichier, déposez-le ou collez des cellules. Les deux exemples du dossier `exemples` sont fictifs. Pour les essayer dans une base de test vide, créez un Livret A et un PEA ouverts en janvier 2024. Les comptes de la démo ont leurs propres dates d’ouverture.

| Colonne | Contenu |
|---|---|
| Date | JJ/MM/AAAA, AAAA-MM-JJ ou numéro de jour Excel au calendrier 1900 |
| Compte | Nom unique ou identifiant local précédé de # |
| Solde | Montant total en euros à la date donnée. Pour un bien, valeur entière avant application de la quote-part |
| Versement | Flux net depuis l’observation précédente. Retrait négatif, zéro explicite en l’absence de mouvement, vide si inconnu |

Le format le plus simple est un tableau à une ligne par compte et par date. Excel accepte la première feuille de données standard, sans formule, de 64 colonnes au plus. Pour les autres classeurs, collez les valeurs seules. Les fichiers déposés doivent peser moins de 5 Mo. Les fichiers texte sont en UTF-8 avec tabulations ou points-virgules, sans séparateur dans les cellules ni cellule multiligne.

- **Ordre des colonnes** mémorise les numéros de colonnes du format choisi. Réinitialisez-les pour reprendre le format standard.
- **Versements programmés sur une période** accepte des lignes comme `01/01/2024;31/12/2024;PEA;200`. Une valeur saisie l’emporte. Le programme s’applique uniquement à partir du deuxième mois consécutif. Les montants déduits restent estimés.
- **Vérification**. Contrôlez les premières lignes, le nombre de nouveaux relevés et les doublons. Un conflit bloque le lot entier. Un mois manquant reste absent.
- **Retour arrière**. Dans Données → Historique, choisissez la version précédant l’import et confirmez. La restauration couvre les comptes, les relevés et les loyers. Les réglages, les prêts, les objectifs et les positions sont conservés séparément. Une archive SQLite contient l’ensemble.
- **Titres**. Utilisez un tableau distinct, avec date, compte, libellé ou ISIN et valeur totale de la ligne. Les titres communs sont regroupés à date et libellé identiques. Une correction remplace la composition entière du compte à cette date. Un relevé plus récent signale une composition à actualiser. Aucun titre n’est revalorisé automatiquement. Les images ne sont pas importées.

## Comment lire les chiffres

**Patrimoine net** = actifs valorisés à votre quote-part moins capital restant dû. Le calcul du prêt suppose des échéances mensuelles constantes, hors assurance. Pour la disponibilité, seuls les délais de 24 heures et de sept jours sont inclus. Vérifiez le classement initial dans Mon profil.

**Salaire**. Le net moyen avant impôt est le brut annuel hors primes multiplié par un coefficient réglable, divisé par douze, auquel s’ajoutent les primes nettes annualisées divisées par douze. Le taux de 77 % est une hypothèse initiale. Un net saisi manuellement remplace le résultat hors primes. Evoli ne reconstitue pas une fiche de paie.

**Projections**. Les soldes financiers excluent l’immobilier et les créances. Les versements interviennent en fin de mois. Les scénarios partagent l’horizon, le taux de rendement et l’inflation. La simulation utilise 2 000 trajectoires reproductibles, avec des rendements annuels lognormaux indépendants répartis sur douze mois. Elle ignore les frais et la fiscalité. Les résultats dépendent entièrement des hypothèses choisies. L’autonomie affichée suppose des dépenses constantes sans rendement. Les repères statistiques sont à saisir avec leur année, leur source et la population concernée.
