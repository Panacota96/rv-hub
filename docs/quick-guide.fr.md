> La version de référence est la version anglaise ([quick-guide.md](quick-guide.md)) ; cette traduction la suit.

# Guide rapide

RV Hub est la porte d'entrée de la suite Rakvor. Il trouve les outils Rakvor installés et contrôle que chacun est
signé par Rakvor, affiche un résumé en lecture seule d'un dossier d'affaire (scellés, exécutions, constats, prochaines
étapes), ouvre l'application de bureau d'un outil sur l'affaire et vérifie toute l'affaire : le journal de l'affaire,
le journal d'audit et les sorties enregistrées de chaque exécution, les horodatages, au besoin à nouveau les scellés,
et un contrôle croisé qui demande à l'outil de chaque exécution de vérifier aussi ses journaux. Il n'ouvre ni ne
modifie jamais les scellés, et la seule chose qu'il écrit dans une affaire est sa propre exécution de vérification.
Comme chaque outil Rakvor, il rapporte des **signaux, pas des verdicts** : une affaire intacte montre que la
vérification n'a trouvé aucune entrée modifiée, supprimée ou déplacée ni aucune sortie modifiée, pas que les scellés ou un constat sont vrais. Cette page couvre les six tâches
courantes. Le guide complet est [usage.fr.md](usage.fr.md), et chaque option est dans [usage-cli.md](usage-cli.md).

```mermaid
flowchart LR
    T["1 · tools"] --> L["3 · launch TOOL --case-dir"]
    C[("Case folder")] --> S["2 · case"]
    S --> L
    L --> C
    C --> V["4 · verify --case-dir"]
    V --> R[("runs/rv-hub/RUN-ID<br/>logs + reports")]
    R --> VL["5 · verify-log / verify-case"]
    R -. "offline run" .-> TS["6 · timestamp"]
```

## Deux façons de l'utiliser

| Mode | Programme | Quand l'utiliser |
| --- | --- | --- |
| Application de bureau (GUI) | `rv-hub-gui.exe` (menu Démarrer : *RV Hub*) | Windows 10/11. Trois onglets : **Outils**, **Affaire** et **Vérifier**. |
| Ligne de commande (CLI) | `rv-hub.exe` | Scripts et les mêmes tâches : `tools`, `case`, `launch`, `verify`, et les commandes de journaux. |

Les deux utilisent le même moteur. Une vérification depuis l'onglet Vérifier et depuis `rv-hub verify` donne les mêmes
constats.

## Application de bureau : ce que fait chaque bouton

Chaque action est écrite, avec son heure, dans le journal de session du hub
(`%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\audit.jsonl`). Les options de Vérifier vont aussi dans le journal
d'audit de l'exécution de vérification elle-même à son démarrage.

| Bouton ou case | Ce qu'il fait | Ce qu'il écrit |
| --- | --- | --- |
| **Outils**, **Affaire**, **Vérifier** (onglets) | Passent d'une vue à l'autre. | `ui_tab_selected` |
| **Actualiser** (onglet Outils) | Cherche à nouveau les outils installés (programmes installés, `%LOCALAPPDATA%\Programs\Rakvor`, le `PATH`, les dossiers ajoutés). | `ui_tools_refreshed`, `ui_tools_listed` |
| **Rechercher les nouvelles versions (tous les outils Rakvor)** | Demande une fois à github.com la dernière version de chaque outil (la vérification elle-même ne télécharge rien ; les boutons **Installer la dernière** et **Mettre à jour vers %{latest}** qu'elle apporte ne téléchargent qu'au clic). | `ui_release_check_changed` |
| **Installer la dernière** ou **Mettre à jour vers %{latest}** (sur la carte d'un outil, par exemple **Mettre à jour vers 0.4.4**) | Affiché quand l'outil n'est pas installé, ou quand la vérification des versions a trouvé une version plus récente. Télécharge depuis github.com l'installateur de la version et `SHA256SUMS`, vérifie le SHA-256 et la signature Rakvor, puis ouvre l'installateur : vous acceptez vous-même la licence. Demande d'abord (le dialogue d'installation, ci-dessous). La liste des outils est actualisée à la fin. Sur une carte non installée, le bouton garde toute son intensité : désactivé avec *Vérification de la dernière version…* pendant la vérification ; remplacé par la raison et **Réessayer** si la vérification a échoué, ou par une note indiquant que l'installation depuis le hub est désactivée quand la vérification des versions est désactivée. Masqué sur une carte installée à jour. Pendant que la liste des outils est établie ou actualisée (démarrage, après une installation) aucune carte ne le propose (*Recherche des outils installés…*) ; l'installation de la version déjà installée est refusée (`install_not_needed`). Fichiers de la version pas encore publiés (HTTP 404) : l'avis dit de réessayer dans quelques minutes. | `ui_install_clicked`, puis (après **Installer**) `install_requested`, `install_downloaded`, `install_checksum_checked`, `install_signature_checked`, `install_launched`, `install_finished`, `install_cleaned` (ou `install_refused` / `install_failed`) |
| **Réessayer** (sur une carte non installée, quand la vérification des versions a échoué) | Relance la vérification des versions de tous les outils. | `ui_release_check_retried` |
| **Installer**, **Annuler** (dialogue d'installation) | Le dialogue ouvert par **Installer la dernière**, **Mettre à jour vers %{latest}** et **Mettre à jour RV Hub** montre le titre et l'id de l'outil, la version à installer (et la version installée), la page de la version et ce qui va se passer (télécharger `setup.exe` et `SHA256SUMS`, vérifier le SHA-256 et la signature Rakvor, ouvrir l'installateur habituel ; pour le hub, le hub se ferme), et ce qu'un résultat positif ne prouve pas : `SHA256SUMS` vient de la même version, donc quiconque contrôle le compte GitHub ou la clé de signature passe les deux vérifications ; la signature ne dit pas quel outil ni quelle version ; la révocation n'est pas vérifiée (détails dans [usage.fr.md](usage.fr.md) 2.7). **Installer** le lance ; **Annuler** ou Échap ne lance rien. **Installer** est écrit avant tout téléchargement, et rien ne démarre s'il ne peut pas l'être ; **Annuler** est aussi enregistré. La ligne de commande (`rv-hub install`) n'a pas de dialogue : c'est déjà une commande explicite. | `ui_install_confirmed`, `ui_install_cancelled` |
| **Mettre à jour RV Hub** (à côté de la ligne de nouvelle version, en haut) | Demande d'abord (dialogue d'installation), puis le même téléchargement et les mêmes contrôles pour l'installateur de RV Hub ; une fois l'installateur ouvert, RV Hub se ferme pour que l'installateur puisse le remplacer. Désactivé pendant une vérification. | les mêmes entrées `install_*`, puis `install_handed_over` et `hub_closing_for_update` |
| **Lancer** (sur la fiche d'un outil) | Ouvre l'application de bureau de l'outil sur l'affaire ouverte (`--case-dir`) ; RV Triage s'ouvre toujours sans affaire. L'exécutable est d'abord haché et sa signature recontrôlée. | `ui_launch_clicked`, puis `tool_launched` |
| **Ouvrir**, **Je comprends le risque, ouvrir**, **Annuler** (dialogue de lancement) | Confirment un lancement sans affaire, ou d'un outil non signé par Rakvor (en indiquant le risque), ou l'annulent. | `ui_launch_without_case_confirmed`, `ui_launch_untrusted_confirmed`, `ui_launch_cancelled` |
| **Parcourir…**, **Ajouter** et **Retirer** (*Dossiers portables*) | Ajoutent un dossier où chercher (par exemple une version décompressée sur une clé USB), ou le retirent. Les dossiers ajoutés sont mémorisés. | `ui_folder_added`, `ui_folder_removed` |
| **Parcourir…** et **Ouvrir** (onglet Dossier), une affaire **Récents**, ou un dossier déposé sur la fenêtre | Ouvrent un dossier d'affaire (celui qui contient `case.json`). La vue est en lecture seule. | `ui_case_opened` |
| **Actualiser** et **Fermer** (onglet Dossier) | Relisent l'affaire (aussi quand la fenêtre reprend le focus), ou la ferment. | `ui_case_refreshed`, `ui_case_closed` |
| **Parcourir…** à côté de **Créer une affaire** (et **Créer une affaire**) | Lance RV HashInv sur un dossier vide : l'outil d'enregistrement crée `case.json` ; RV Hub ne l'écrit jamais. | `ui_create_case_clicked` |
| **Parcourir…** à côté de **Copies des scellés dans** | Le dossier où sont maintenant les scellés, quand ils ne sont plus à leur chemin enregistré (partagé avec l'onglet Vérifier). | `ui_case_evidence_dir_changed` |
| **Ouvrir %{tool}** (un par étape suggérée, par exemple **Ouvrir RV Timeline**) | Ouvre l'outil suggéré sur l'affaire. | `ui_launch_clicked`, puis `tool_launched` |
| **Aller à Vérifier** (première étape quand le journal de l'affaire est rompu) | Ouvre l'onglet Vérifier sur cette affaire. | `ui_tab_selected` |
| **Copier la commande** (sous un horodatage en attente) | Copie la commande `timestamp` de cette exécution, à coller dans un terminal une fois en ligne. Rien n'est lancé. | - |
| **Hacher aussi à nouveau les scellés enregistrés** (onglet Vérifier) | Relit chaque élément enregistré et le compare avec le registre. | `ui_rehash_changed` |
| **Demander aussi à l'outil de chaque exécution de vérifier ses journaux (outils installés et signés par Rakvor)** | Le contrôle croisé (activé par défaut). | `ui_crosscheck_changed` |
| **Parcourir…** à côté de **AC de l'horodatage** | Contrôle aussi la chaîne de certificats de la TSA de chaque jeton par rapport à ces racines. | `ui_tsa_ca_changed` |
| Cases des algorithmes (*2. Algorithmes d'empreinte (1 ou 2)*), langue des rapports, expert, référence | Les réglages de l'exécution de vérification. | `ui_hash_selection_changed`, `ui_language_changed` |
| **Horodatage RFC 3161** : **Le demander (n'envoie qu'une empreinte)** (case) et l'adresse de la TSA (*4. Confiance*) et **Parcourir…** à côté de **Certificat de signature (.p12/.pfx)** | Horodater le journal d'audit de l'exécution de vérification (qualifié eIDAS seulement avec un prestataire qualifié, voir la tâche 6) ; signer chaque PDF avec votre certificat (son **Mot de passe du certificat** reste en mémoire seulement, jamais journalisé). La fiche de possession se choisit dans la même section. | `ui_timestamp_changed`, `ui_signing_certificate_changed`, `ui_jurisdiction_changed` |
| **Lancer la vérification** | Lance la vérification avec les réglages affichés. | `ui_verify_started` (et `ui_start_clicked` dans l'exécution) |
| **Annuler** | Arrête la vérification. | `ui_cancel_clicked` |
| **Ouvrir le rapport**, **Ouvrir le dossier de l'exécution** | Ouvrent la page de statistiques ou `<case>/runs/rv-hub/<RUN-ID>`. | `ui_report_opened`, `ui_run_folder_opened` |
| **Fermer** (à côté d'un avis) | Ferme l'avis (un avis long revient à la ligne à la largeur de la fenêtre). | Rien |
| **Mode d'emploi** (barre du haut, à côté des onglets) | Ouvre l'aide de l'onglet courant : à quoi il sert, les étapes, chaque champ (obligatoire ou facultatif, valeur par défaut, quoi saisir, ce qui le rend invalide) et ce qu'il écrit. Passez à l'aide d'un autre onglet en haut du panneau ; **Fermer** ou Échap le ferme ; **Ouvrir le guide** demande au système d'ouvrir cette page depuis le dossier d'installation. Les champs obligatoires sont marqués ` *` dans la fenêtre, et chaque champ affiche sa signification au survol. | `ui_help_opened`, `ui_help_screen_selected`, `ui_help_guide_opened`, `ui_help_closed` |

Le sélecteur **Langue de l'interface** (en haut à droite) est enregistré comme `ui_interface_language_changed`.

## Aide intégrée : les champs de chaque onglet

Le même texte que le panneau **Mode d'emploi**, généré depuis `i18n/fr.json` (section `help`) : un test échoue si les deux diffèrent.

<!-- help:begin (generated from i18n help data: do not edit by hand) -->

### Outils

Liste les outils Rakvor installés sur ce PC, vérifie que chacun est signé par Rakvor et ouvre un outil sur l'affaire ouverte. Il peut aussi installer ou mettre à jour un outil depuis sa version officielle.

1. Lisez chaque carte : version, où il a été trouvé et le badge de signature (Signé Rakvor, Non signé, Signé par une autre racine, Signature invalide).
2. Pour une copie portable (par exemple sur une clé USB), saisissez son dossier dans Ajouter un dossier portable et appuyez sur Ajouter.
3. Ouvrez d'abord une affaire dans l'onglet Affaire si l'outil doit travailler dessus, puis appuyez sur Lancer sur la carte de l'outil.
4. Confirmez dans la boîte de dialogue quand aucune affaire n'est ouverte ou que l'outil n'est pas signé par Rakvor (lisez d'abord le risque).
5. Pour installer ou mettre à jour, laissez la recherche de versions active, appuyez sur Installer la dernière ou Mettre à jour vers &lt;version&gt;, lisez la boîte de dialogue et appuyez sur Installer. Les boutons Installer la dernière et Mettre à jour des cartes n'apparaissent qu'une fois la liste des outils installés établie.

| Champ (tel qu'affiché) | Ce qu'il signifie | Obligatoire ? | Quoi saisir | Invalide si |
| --- | --- | --- | --- | --- |
| **Langue de l'interface** | Langue des libellés de la fenêtre et de cette aide. Elle ne change pas la langue des rapports. | Facultatif (par défaut : anglais, ou la dernière langue choisie) | Choisissez English, Español ou Français dans la liste (en haut à droite). | - |
| **Rechercher les nouvelles versions (tous les outils Rakvor)** | Active ou désactive la recherche de versions de tous les outils Rakvor de ce PC : une requête par outil vers sa page publique de versions sur github.com. Désactivée, elle masque aussi les boutons d'installation et de mise à jour. | Facultatif (par défaut : cochée, sauf si RV_NO_UPDATE_CHECK=1 ou si elle a été désactivée avant) | Cochez ou décochez. | - |
| **Actualiser** | Recherche à nouveau les outils installés (programmes installés, %LOCALAPPDATA%\Programs\Rakvor, le PATH et les dossiers ajoutés) et les versions publiées. | Bouton | Cliquez. | - |
| **Lancer** | Ouvre l'application de bureau de l'outil sur l'affaire ouverte (--case-dir), ou sans affaire s'il n'y en a pas ; RV Triage s'ouvre toujours sans affaire. L'exécutable est d'abord haché et sa signature vérifiée à nouveau. | Bouton | Cliquez (désactivé si l'outil n'est pas installé). | Refusé si l'exécutable a changé depuis qu'il a été listé. |
| **Ouvrir** | La boîte de dialogue de lancement, pour un lancement sans affaire, un outil de collecte ou un outil non signé par Rakvor : Ouvrir (ou Je comprends le risque, ouvrir) démarre l'outil, Annuler ne démarre rien. Votre réponse est enregistrée. | Bouton | Lisez la boîte de dialogue, puis cliquez sur Ouvrir ou Annuler (Échap annule). | - |
| **Installer la dernière** | Installer la dernière (outil non installé) ou Mettre à jour vers &lt;version&gt; (version plus récente trouvée) : télécharge depuis github.com l'installateur et SHA256SUMS de la version, vérifie le SHA-256 et la signature Rakvor, puis ouvre l'installateur normal. | Bouton | Cliquez, puis confirmez dans la boîte de dialogue d'installation. | Refusé si le SHA-256 ne correspond pas à SHA256SUMS ou si la signature ne remonte pas à la racine Rakvor. L'installation de la même version ou d'une version antérieure est refusée. Pour réinstaller, utilisez rv-hub install &lt;tool&gt; --reinstall. |
| **Réessayer** | Relance la recherche de versions de tous les outils après un échec (par exemple sans réseau). | Bouton | Cliquez. | - |
| **Installer** | La boîte de dialogue d'installation : l'outil, la version, la page de la version, les étapes et ce qu'une vérification réussie ne prouve pas. Installer lance le téléchargement ; Annuler ou Échap ne lance rien. Installer est enregistré avant tout téléchargement. | Bouton | Lisez la boîte de dialogue, puis cliquez sur Installer ou Annuler. | Installer est désactivé pendant une autre installation, si la recherche de versions est désactivée ou (RV Hub) pendant une vérification. |
| **Mettre à jour RV Hub** | Affiché en haut quand une version plus récente de RV Hub existe : l'installe de la même façon, puis RV Hub se ferme pour que l'installateur le remplace. | Bouton | Cliquez, puis confirmez dans la boîte de dialogue d'installation. | Désactivé pendant une vérification. |
| **Ajouter un dossier portable** | Un dossier contenant une copie portable d'un outil Rakvor (par exemple une version décompressée sur une clé USB). Il est mémorisé et parcouru à chaque actualisation. | Facultatif (par défaut : aucun dossier ajouté) | Un chemin de dossier, par exemple E:\rakvor-portable ; appuyez sur Ajouter ou Entrée, ou utilisez Parcourir... | Pas un dossier existant, ou déjà ajouté. |
| **Retirer** | Retire un dossier ajouté de la liste ; le dossier lui-même n'est pas touché. | Bouton | Cliquez sur Retirer à côté du dossier. | - |

Ce qu'il écrit et affiche:

- Journal de session : %LOCALAPPDATA%\Rakvor\RV Hub\logs\&lt;SESSION-ID&gt;\audit.jsonl (chaque clic, lancement et étape d'installation avec son heure UTC), avec audit.log et environment.json dans le même dossier.
- Réglages : %LOCALAPPDATA%\Rakvor\RV Hub\settings.json (dossiers ajoutés, affaires récentes, langue de l'interface).
- À l'écran : une carte par outil avec sa version, sa source, son chemin, son badge de signature et sa ligne de version ; lancements et installations se terminent par un avis.
- Rien n'est écrit dans un dossier d'affaire depuis cet écran ; une installation télécharge dans un dossier temporaire qu'une installation suivante supprime.

### Affaire

Affiche un résumé en lecture seule d'un dossier d'affaire : référence, fiche de possession, contrôle du journal de l'affaire, éléments de preuve enregistrés, chaque exécution d'outil avec ses constats et les prochaines étapes suggérées. Rien n'est modifié dans le dossier de l'affaire.

1. Saisissez ou parcourez le dossier de l'affaire (celui qui contient case.json) et appuyez sur Ouvrir, choisissez une affaire dans Récents, ou déposez le dossier sur la fenêtre.
2. Lisez l'en-tête (référence, fiche de possession, contrôle du journal), puis les tableaux Éléments de preuve et Exécutions.
3. Si les éléments ont été déplacés, remplissez Copies des scellés dans avec le dossier où ils sont maintenant.
4. Utilisez les boutons Ouvrir &lt;outil&gt; de Prochaines étapes suggérées pour ouvrir le bon outil sur l'affaire.
5. Pas encore d'affaire : saisissez un dossier vide à côté de Créer une affaire et appuyez sur Créer une affaire ; RV HashInv s'ouvre pour la créer.

| Champ (tel qu'affiché) | Ce qu'il signifie | Obligatoire ? | Quoi saisir | Invalide si |
| --- | --- | --- | --- | --- |
| **Dossier de l'affaire** | Le dossier d'affaire à afficher : celui qui contient case.json, créé par l'outil d'enregistrement (RV HashInv). | Obligatoire | Un chemin de dossier, par exemple E:\CASE-014 ; appuyez sur Ouvrir ou Entrée, utilisez Parcourir..., la liste Récents, ou déposez le dossier sur la fenêtre. | Pas un dossier. Un dossier sans case.json s'ouvre avec l'avis qu'il n'est pas encore une affaire. |
| **Récents** | Les affaires ouvertes auparavant sur ce PC (gardés dans settings.json). | Facultatif (par défaut : aucune tant qu'aucune affaire n'a été ouverte) | Choisissez-en un dans la liste. | - |
| **Actualiser** | Relit le dossier de l'affaire (fait aussi quand la fenêtre reprend le focus). | Bouton | Cliquez (affiché quand une affaire est ouverte). | - |
| **Fermer** | Ferme la vue de l'affaire ; rien n'est écrit. | Bouton | Cliquez (affiché quand une affaire est ouverte). | - |
| **Créer une affaire** | Un dossier vide ou nouveau pour une nouvelle affaire. RV Hub n'écrit jamais case.json : il ouvre RV HashInv (l'outil d'enregistrement), qui y crée l'affaire. | Facultatif (par défaut : vide (rien n'est créé)) | Un chemin de dossier, par exemple E:\CASE-015, puis appuyez sur Créer une affaire. | Vide, un fichier au lieu d'un dossier, un dossier qui est déjà une affaire ou n'est pas vide, ou RV HashInv non installé. |
| **Copies des scellés dans** | Où sont maintenant les copies des éléments de preuve, quand elles ne sont plus à leur chemin enregistré : les suggestions et le nouveau hachage y lisent les fichiers. Partagé avec l'onglet Vérifier. | Facultatif (par défaut : vide (les chemins enregistrés)) | Un chemin de dossier, par exemple E:\copies, ou Parcourir... ; laissez vide si les éléments sont là où ils ont été enregistrés. | Un dossier qui n'existe pas est refusé et le champ réaffiche la valeur précédente. |
| **Ouvrir &lt;tool&gt;** | Ouvre l'outil suggéré sur le dossier (un bouton par suggestion, par exemple Ouvrir RV Timeline). | Bouton | Cliquez. | - |

Ce qu'il écrit et affiche:

- Rien n'est écrit dans le dossier de l'affaire : la vue est en lecture seule.
- Journal de session : %LOCALAPPDATA%\Rakvor\RV Hub\logs\&lt;SESSION-ID&gt;\audit.jsonl enregistre chaque affaire ouverte, actualisée ou fermée et chaque outil lancé.
- À l'écran : l'en-tête, le tableau Éléments de preuve (ID, fichier, taille, examiné par), le tableau Exécutions (outil, ID d'exécution, heure, constats É/M/F/I, horodatage, statut), les constats par gravité, les problèmes de lecture et les suggestions.
- Le dossier est relu quand la fenêtre reprend le focus (un outil a pu ajouter une exécution).

### Vérifier

Vérifie toute l'affaire : le journal de l'affaire, le journal d'audit et les sorties enregistrées de chaque exécution, les horodatages, éventuellement les éléments de preuve, et un contrôle croisé par l'outil de chaque exécution. Une affaire intacte indique que la vérification n'a trouvé aucune entrée modifiée, supprimée ou réordonnée ni aucune sortie modifiée (la troncature et la réécriture complète d'un journal nécessitent une ancre extérieure : le journal de l'affaire ou un horodatage), pas qu'un constat est vrai.

1. Remplissez Dossier de l'affaire (il suit l'affaire ouverte dans l'onglet Affaire).
2. Choisissez les options : nouveau hachage des éléments, contrôle croisé, AC de l'horodatage, un ou deux algorithmes d'empreinte.
3. Indiquez la langue des rapports, l'expert et (facultatif) la référence de l'affaire ; vérifiez la fiche de possession, l'horodatage et le certificat de signature facultatif.
4. Appuyez sur Lancer la vérification et suivez la barre de progression ; Annuler l'arrête et écrit des rapports partiels.
5. Lisez le résumé et le tableau Résultats, puis appuyez sur Ouvrir le rapport ou Ouvrir le dossier de l'exécution.

| Champ (tel qu'affiché) | Ce qu'il signifie | Obligatoire ? | Quoi saisir | Invalide si |
| --- | --- | --- | --- | --- |
| **Dossier de l'affaire** | Le dossier d'affaire à vérifier (celui qui contient case.json). | Obligatoire | Un chemin de dossier, par exemple E:\CASE-014, ou Parcourir... ; rempli avec le dossier de l'affaire ouverte dans l'onglet Affaire. | Vide (Lancer la vérification reste désactivé), pas un dossier d'affaire, ou une référence d'une autre affaire. |
| **Hacher aussi à nouveau les scellés enregistrés** | Relit chaque élément de preuve enregistré et compare ses empreintes avec le registre. | Facultatif (par défaut : décochée) | Cochez pour hacher à nouveau (plus lent sur de gros éléments). | - |
| **Copies des scellés dans** | Où sont maintenant les copies des éléments, pour le nouveau hachage, quand elles ne sont pas à leur chemin enregistré. Partagé avec l'onglet Affaire. | Facultatif (par défaut : vide (les chemins enregistrés)) | Un chemin de dossier ou Parcourir... (actif quand le nouveau hachage est coché). | Avec le nouveau hachage coché, la vérification ne peut pas démarrer si le chemin ne désigne pas un dossier existant. Le chemin saisi reste dans le champ pour que vous puissiez le corriger. |
| **Demander aussi à l'outil de chaque exécution de vérifier ses journaux (outils installés et signés par Rakvor)** | Demande à l'outil de chaque exécution (installé et signé par Rakvor) de vérifier aussi ses journaux, et signale un désaccord. | Facultatif (par défaut : cochée) | Cochez ou décochez. | - |
| **AC de l'horodatage** | Certificats racine PEM ou DER pour vérifier la chaîne du certificat de l'autorité d'horodatage de chaque jeton (--tsa-ca). | Facultatif (par défaut : vide (chaîne non vérifiée)) | Un fichier .pem, .crt, .cer ou .der, ou Parcourir... ; laissez vide pour ne pas vérifier la chaîne. | Un fichier inexistant ou illisible : le lancement est refusé avec un message. |
| **2. Algorithmes d'empreinte (1 ou 2)** | Les algorithmes d'empreinte du nouveau hachage et des fichiers de l'exécution. | Obligatoire | Cochez un ou deux parmi md5, sha1, sha256, sha512, sha3-256, blake3 (sha256 au départ) ; avec deux cochés, les autres sont désactivés. | Aucun algorithme ou plus de deux (la dernière case ne peut pas être décochée). |
| **Langue des rapports** | Langue des rapports : English, Español, Français ou les trois. | Facultatif (par défaut : La langue de l'interface) | Choisissez dans la liste. | - |
| **Dossier de sortie si le journal de l'affaire est rompu** | Où l'exécution est écrite seulement si le journal de l'affaire est rompu ; sinon elle va toujours dans le dossier de l'affaire. | Facultatif (par défaut : rakvor-out) | Un chemin de dossier, par exemple D:\rakvor-out. | - |
| **Expert** | Votre nom tel qu'il figure dans le journal d'audit et les rapports. | Facultatif (par défaut : votre utilisateur Windows) | Texte libre, par exemple Expert 1. | - |
| **Référence de l'affaire** | La référence de l'affaire, comparée à case.json. | Facultatif (par défaut : vide (la référence de case.json)) | Texte, par exemple CASE-2026-014 ; laissez vide pour utiliser la référence de l'affaire. | Une référence d'une autre affaire est refusée. |
| **Fiche de possession** | La fiche de possession jointe aux rapports : Colombie (Fiscalía) ou France (scellé). | Facultatif (par défaut : Colombie) | Choisissez dans la liste. | - |
| **Horodatage de confiance** | Ajoute un horodatage (RFC 3161) au journal d'audit de l'exécution, depuis l'adresse d'horodatage affichée. | Facultatif (par défaut : cochée, l'adresse d'horodatage de DigiCert) | Cochez, et gardez ou saisissez l'adresse de l'autorité d'horodatage (une URL http:// ou https://). | Autorité injoignable : l'exécution continue et un avertissement signale l'horodatage manquant (ajoutez-le plus tard avec rv-hub timestamp). |
| **Certificat de signature (.p12/.pfx)** | Votre certificat PKCS#12 (.p12 ou .pfx) : chaque rapport PDF est signé avec. Le fichier doit contenir une clé privée RSA. | Facultatif (par défaut : vide (PDF non signés)) | Un chemin de fichier ou Parcourir... ; laissez vide pour des PDF non signés. Le chemin saisi est appliqué quand le champ perd le focus ou quand on appuie sur Entrée. | Un fichier inexistant : le lancement est refusé avec un message. |
| **Mot de passe du certificat** | Le mot de passe du certificat de signature. Gardé en mémoire seulement, jamais écrit dans un journal. | Facultatif (par défaut : vide) | Le mot de passe du certificat. | Un mot de passe erroné : le certificat ne peut pas être ouvert et une erreur s'affiche. |
| **Lancer la vérification** | Lance la vérification avec les réglages affichés ; ils sont verrouillés pendant l'exécution. | Bouton | Cliquez (actif quand Dossier de l'affaire est rempli). | - |
| **Annuler** | Arrête la vérification après l'élément en cours ; des rapports partiels sont écrits et l'annulation figure dans le journal d'audit. | Bouton | Cliquez (affiché pendant l'exécution). | - |
| **Ouvrir le rapport** | Ouvre la page de statistiques (rapport HTML) de l'exécution. | Bouton | Cliquez après l'exécution. | - |
| **Ouvrir le dossier de l'exécution** | Ouvre le dossier des résultats : &lt;CASE&gt;\runs\rv-hub\&lt;RUN-ID&gt;, ou le dossier de sortie quand le journal de l'affaire est rompu. | Bouton | Cliquez après l'exécution. | - |

Ce qu'il écrit et affiche:

- L'exécution de vérification : &lt;CASE&gt;\runs\rv-hub\&lt;RUN-ID&gt;\logs (audit.jsonl, audit.log, hashes.csv, environment.json, timestamp-SEQ.tsr/.json) et &lt;CASE&gt;\runs\rv-hub\&lt;RUN-ID&gt;\reports (statistics.json, .html et .pdf par langue, un dossier par élément).
- case-log.jsonl du dossier de l'affaire reçoit run_started et run_finished pour cette exécution ; aucun élément de preuve ni rien d'autre de l'affaire n'est modifié.
- Seulement si le journal de l'affaire est rompu, l'exécution est écrite dans Dossier de sortie.
- À l'écran : progression, temps écoulé et restant, comptes par gravité, codes de constat, le tableau Résultats (élément, type, statut, constats) et les avertissements.
- Journal de session : %LOCALAPPDATA%\Rakvor\RV Hub\logs\&lt;SESSION-ID&gt;\audit.jsonl enregistre les options et le lancement ; les options vont aussi dans le journal d'audit de l'exécution.

Les éléments de preuve ne sont jamais modifiés : les outils Rakvor les lisent seulement. Chaque résultat est un signal, pas un verdict : il dit ce qui a été observé, pas ce que cela prouve.
<!-- help:end -->

## Tâche 1 : Lister les outils installés

1. Vérifiez une fois le binaire sur ce PC : `rv-hub self-test` doit afficher `PASS` pour chaque algorithme (code de
   sortie 0).
2. Listez les outils ; ajoutez `--add-folder` pour un dossier portable, `--check-signatures` pour le détail de chaque
   signature, `--check-updates` pour demander à github.com les dernières versions, `--json` pour les scripts :

   ```powershell
   rv-hub tools
   ```

3. Lisez le tableau. Sur un poste où trois anciennes versions de Rakvor sont installées (chemins d'installation
   raccourcis en `%LOCALAPPDATA%`), il affiche :

   ```text
   TOOL          VERSION  SOURCE                 SIGNATURE        PATH
   rv-certcheck  0.2.0    registry+PATH          signed (Rakvor)  %LOCALAPPDATA%\Programs\Rakvor\RV CertCheck
   rv-hashinv    0.3.1    registry+PATH+builtin  signed (Rakvor)  %LOCALAPPDATA%\Programs\Rakvor\RV HashInv
   rv-pdfauth    0.2.1    registry+PATH+builtin  signed (Rakvor)  %LOCALAPPDATA%\Programs\Rakvor\RV PDFAuth
   rv-triage     -        builtin                not installed    -
   rv-imgauth    -        builtin                not installed    -
   rv-rsmf       -        builtin                not installed    -
   rv-mailauth   -        builtin                not installed    -
   rv-avauth     -        builtin                not installed    -
   rv-timeline   -        builtin                not installed    -
   rv-report     -        builtin                not installed    -

   3 tool(s) found. Signature check: Authenticode, chain to the Rakvor root.
   ```

**Ce qu'elle écrit :** seulement le journal de session du hub (`%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\`, ou
`RV_HUB_DATA_DIR`), avec le SHA-256 de chaque exécutable. Aucun dossier d'affaire n'est écrit.

**Comment lire le résultat :** `signed (Rakvor)` signifie une signature Authenticode valide qui remonte à la racine
Rakvor. Un exécutable non signé (une version de développement) donne une ligne d'avertissement et le code de sortie 0 ;
un exécutable signé sous une autre racine ou dont la signature ne se vérifie pas donne le code de sortie 3 : n'utilisez
pas cette copie. Un outil dont `describe` échoue (une ancienne version) est décrit avec la table intégrée, avec une
ligne qui le dit.

Options de tools :

| Option | Ce qu'elle règle |
| --- | --- |
| `--add-folder` | Chercher aussi des outils dans ce dossier et ses sous-dossiers (à répéter pour plusieurs). |
| `--check-signatures` | Afficher la signature de chaque exécutable (état, constat, raison ou empreinte de la racine). |
| `--check-updates` | Demander à github.com la dernière version de chaque outil (simple avertissement). |
| `--json` | Un objet JSON pour les scripts. |
| `--lang` (`-l`) | Langue du texte affiché : en, es ou fr. |
| `--actor` (`-a`) | Nom écrit dans le journal de session. |

## Tâche 2 : Lire le résumé d'une affaire

1. Indiquez à `case` le dossier de l'affaire (celui qui contient `case.json`) ; ajoutez `--evidence-dir` quand les
   copies des scellés ne sont plus à leur chemin enregistré, `--add-folder` pour utiliser les outils d'un dossier
   portable dans les suggestions :

   ```powershell
   rv-hub case --case-dir case
   ```

2. Lisez le résumé. Sur une copie de l'affaire d'exemple (`examples\sample\case`) dans `case` :

   ```text
   Case SAMPLE-1  jurisdiction: Colombia  created: 2026-10-29T11:00:57.077Z
     case
   Evidence items: 5
   Case log: intact (quick check; `rv-hub verify` verifies the whole case)
   Findings: high 0, medium 0, low 1, info 6

   Runs:
     TOOL        RUN ID                   STARTED (UTC)             STATUS     FINDINGS H/M/L/I  TIMESTAMP
     rv-hashinv  20261029T110057Z-48a8f9  2026-10-29T11:00:57.104Z  completed  0/0/0/0           off
     rv-pdfauth  20261029T110057Z-221da1  2026-10-29T11:00:57.182Z  completed  0/0/0/1           off
     rv-imgauth  20261029T110057Z-95dba9  2026-10-29T11:00:57.273Z  completed  0/0/1/2           off
     rv-rsmf     20261029T110057Z-c0bff8  2026-10-29T11:00:57.396Z  completed  0/0/0/3           off

   Problems: none

   Suggested next steps:
     - rv-hub launch rv-timeline: Runs of two or more tools are complete and no case timeline has been built yet: RV Timeline puts their events in one timeline.
   ```

**Ce qu'elle écrit :** rien. Le dossier de l'affaire est lu, jamais modifié.

**Comment lire le résultat :** c'est un résumé, pas une vérification : le contrôle du journal de l'affaire est rapide,
et les constats sont les décomptes propres des outils. Chaque suggestion dit pourquoi ; elle ne remplace jamais le
jugement de l'expert. `--json` affiche un objet `rakvor.hub-case/1`. Le code de sortie 1 signifie que le dossier n'a pas
de `case.json` (le résumé est quand même affiché) ; le code de sortie 2, un dossier qui n'existe pas.

Options de case :

| Option | Ce qu'elle règle |
| --- | --- |
| `--case-dir` | Le dossier de l'affaire. Obligatoire. |
| `--evidence-dir` | Où sont maintenant les copies des scellés (cherchées par nom de fichier). |
| `--add-folder` | Utiliser aussi les outils de ce dossier pour les suggestions. |
| `--json` | Un objet `rakvor.hub-case/1`. |
| `--lang` (`-l`) | Langue du texte affiché et des raisons des suggestions. |

## Tâche 3 : Ouvrir un outil sur l'affaire

1. Choisissez l'outil (parmi les suggestions, ou n'importe quel outil listé) :

   ```powershell
   rv-hub launch rv-timeline --case-dir case
   ```

2. L'application de bureau de l'outil s'ouvre avec le dossier de l'affaire déjà rempli, et le hub affiche son
   identifiant de processus. Un outil non signé par Rakvor (une version de développement) est refusé sauf si vous
   ajoutez `--yes-untrusted`, qui est enregistré d'abord. Utilisez `--add-folder` pour une copie portable, `--lang` et
   `--actor` pour les messages et le journal de session.

**Ce qu'elle écrit :** le journal de session (`tool_launched` avec l'outil, la version, le SHA-256 de l'exécutable, la
signature, l'affaire et le pid). L'outil écrit sa propre exécution dans l'affaire.

**Comment lire le résultat :** le code de sortie 0 signifie que l'outil a démarré. Le code de sortie 1 signifie qu'il
n'est pas installé ou n'a pas pu démarrer ; le code de sortie 2, un nom d'outil inconnu ou, pour un outil d'analyse,
un dossier qui n'est pas une affaire ; le code de sortie 3, un outil non signé par Rakvor sans `--yes-untrusted`, ou un
exécutable modifié depuis qu'il a été listé. RV Triage (collecte) s'ouvre toujours sans l'affaire : il tourne sur la
machine collectée.

## Tâche 4 : Vérifier une affaire

1. Lancez `verify` sur le dossier de l'affaire :

   ```powershell
   rv-hub verify --case-dir case --lang es --actor "Ana Ruiz" --no-timestamp
   ```

2. Lisez le résumé. Sur la même copie, sur un poste où RV HashInv et RV PDFAuth sont installés (on peut donc les
   interroger ; RV ImgAuth et RV RSMF non) :

   ```text
   DONE  run 20261201T171519Z-42cc3e
     items: 5  bytes: 66337  errors: 0  elapsed: 13.6 s
     findings: high 0, medium 0, low 0, info 6
     codes: CROSSCHECK_UNAVAILABLE, RUN_LOG_INTACT
     timestamp: off
     report: case\runs/rv-hub/20261201T171519Z-42cc3e\reports\statistics.es.html
     logs:   case\runs/rv-hub/20261201T171519Z-42cc3e\logs
     case:   SAMPLE-1 (run recorded in the case log) | runs 4 (intact 4, broken 0, outputs changed 0, not in case log 0) | evidence re-hashed 0 (match 0, differ 0, missing 0) | cross-check agree 2, disagree 0, not done 2
   ```

3. Pour relire les scellés, ajoutez `--rehash` (et `--evidence-dir` là où sont maintenant les copies). Avec une copie
   de `examples\sample\evidence` dans `copies`, `rv-hub verify --case-dir case --rehash --evidence-dir copies --crosscheck off
   --no-timestamp` se termine par `evidence re-hashed 5 (match 5, differ 0, missing 0)`.

**Ce qu'elle écrit :** sa propre exécution dans l'affaire, `<case>\runs\rv-hub\<RUN-ID>\` (journaux et rapports, un
élément par journal d'affaire, exécution et fichier de scellé), et les entrées `run_started` et `run_finished` de
l'exécution dans `case-log.jsonl`. Rien d'autre ne change dans l'affaire. Quand le journal de l'affaire lui-même échoue
à la vérification, il n'est jamais prolongé : l'exécution va dans `--out`.

**Comment lire le résultat :** le code de sortie 0 signifie aucun constat de gravité haute : chaque chaîne, lien,
horodatage et sortie enregistrée contrôlés sont intacts. `CROSSCHECK_UNAVAILABLE` (info) signifie que l'outil d'une
exécution n'a pas pu être interrogé (pas installé ici) ; une réponse différente de cet outil est le constat haut
`TOOL_VERIFY_DISAGREES`. Le code de sortie 3 signifie au moins un constat haut (une exécution cassée, une sortie
modifiée, un scellé qui diffère du registre). Une affaire intacte montre que la vérification n'a trouvé
aucune entrée modifiée, supprimée ou déplacée ni aucune sortie modifiée (la troncature d'un journal ou sa réécriture
complète ne se détecte qu'avec une ancre extérieure : le journal de l'affaire ou un horodatage) ; elle ne prouve pas
qu'un constat est juste.

Options de verify :

| Option | Ce qu'elle règle |
| --- | --- |
| `--case-dir` | Le dossier de l'affaire. Obligatoire. |
| `--rehash` | Relire aussi chaque fichier de scellé enregistré. |
| `--evidence-dir` | Où sont maintenant les copies des scellés (cherchées par nom de fichier). |
| `--evidence` (`-E`) | Seulement ces identifiants de scellés (`E0001,E0002`). |
| `--crosscheck` | `auto` (par défaut : interroger l'outil de chaque exécution) ou `off`. |
| `--add-folder` | Chercher aussi dans ce dossier les outils à interroger. |
| `--tool-exe` | Interroger cet exécutable pour un outil (`rv-pdfauth=D:\portable\rv-pdfauth.exe`). |
| `--tsa-ca` | Paquet d'AC auquel le certificat de la TSA de chaque jeton doit remonter. |
| `--hash` (`-H`) | Un ou deux parmi md5, sha1, sha256, sha512, sha3-256, blake3 (sha256 par défaut). |
| `--lang` (`-l`) | Langue(s) des rapports : en, es, fr (séparées par des virgules) ou all. |
| `--actor` (`-a`) | Nom de l'expert dans le journal d'audit et les rapports. |
| `--case` (`-c`) | L'identifiant de l'affaire : s'il est donné, il doit correspondre à `case.json`. |
| `--jurisdiction` (`-j`) | Enregistrée ; la juridiction propre de l'affaire fixe la fiche de possession. |
| `--out` (`-o`) | Où va l'exécution seulement quand le journal de l'affaire est cassé (`rakvor-out` par défaut). |
| `--progress` (`-p`) | bar, jsonl ou none. |
| `--tsa-url`, `--no-timestamp` | Autorité RFC 3161 pour le journal propre de l'exécution, ou aucune demande (tâche 6). |
| `--sign-cert`, `--sign-pass-env` | Signer chaque PDF avec votre certificat ; la variable qui contient son mot de passe. |

## Tâche 5 : Vérifier un journal ou un dossier d'affaire

1. Contrôlez le journal d'audit d'une exécution avec `verify-log` (une exécution de vérification de rv-hub, un journal
   de session du hub, ou l'exécution de n'importe quel outil Rakvor), ou tout le dossier de l'affaire avec
   `verify-case` :

   ```powershell
   rv-hub verify-log case\runs\rv-hub\20261201T171519Z-42cc3e\logs
   rv-hub verify-case case
   ```

2. Lisez la sortie (après les deux vérifications de la tâche 4) :

   ```text
   OK  32 entries, chain intact: case\runs\rv-hub\20261201T171519Z-42cc3e\logs\audit.jsonl
       truncation: the final entry #32 is anchored by the case log (run_finished)
       outputs: 60 verified of 60 recorded (sha256)
   OK  case SAMPLE-1: 14 case-log entries, 5 registered items, 6 runs verified: case
       outputs: 317 verified of 317 recorded by the runs' audit logs
       final case-log entry: #14 9f2c…
       note: a case whose logs were all rewritten, or cut at the end with their run folders, cannot be told from an original: compare the final hash with a copy kept elsewhere
   ```

3. Ajoutez `--tsa-ca <TSA roots.pem>` à `verify-log` pour contrôler aussi la chaîne de certificats de la TSA, et
   `--rehash` à `verify-case` pour relire chaque élément enregistré.

**Ce qu'elle écrit :** rien. Les deux commandes lisent seulement.

**Comment lire le résultat :** `OK` (code de sortie 0) signifie qu'aucune entrée n'a été modifiée, supprimée ou
réordonnée, que le journal atteint toujours l'entrée enregistrée par le journal de l'affaire (la ligne `truncation` dit quelles entrées sont ancrées), et que chaque sortie enregistrée a
toujours son empreinte. `verify-case` est le même contrôle que dans chaque outil Rakvor ; `verify` (tâche 4) y ajoute
le rapport, les constats par élément et le contrôle croisé. Un dossier d'exécution que le journal de l'affaire n'annonce pas, ou une exécution terminée
dont la fin y manque, est aussi un problème. Les éléments enregistrés sur un chemin réseau sont nommés, pas ouverts,
sauf si vous ajoutez `--allow-network-paths` : ce chemin a été écrit par la personne qui a créé l'affaire. Ajoutez
`--tsa-ca <fichier de CA>` pour vérifier aussi qui a émis les horodatages ; sans lui, c'est un avertissement. `BROKEN` (code de sortie 3) liste un problème par ligne.
Le code de sortie 1 signifie que le journal ou le fichier `--tsa-ca` ne peut pas être lu (`verify-log`), ou que le
dossier n'est pas un dossier d'affaire (`verify-case`).

## Tâche 6 : Ajouter l'horodatage après un travail hors ligne

1. Hors ligne, vérifiez avec `--no-timestamp` (ou `RV_NO_TIMESTAMP=1`) ; sans cette option, une exécution hors ligne
   affiche `timestamp: pending`.
2. Une fois le réseau revenu, horodatez le dossier des journaux de l'exécution :

   ```powershell
   rv-hub timestamp case\runs\rv-hub\20261201T171540Z-86228c\logs
   ```

3. Lisez le résultat : `OK  timestamp 2026-12-01T17:15:51Z by http://timestamp.digicert.com covers entry #51`.
   Utilisez `--tsa-url` pour choisir une autre autorité, et `--actor` pour nommer l'expert dans la nouvelle entrée
   d'audit.
4. Lancez `verify-log` sur le même dossier. Il affiche maintenant la ligne d'horodatage et `TSA signature valid` :

   ```text
   OK  52 entries, chain intact: case\runs\rv-hub\20261201T171540Z-86228c\logs\audit.jsonl
       timestamp 2026-12-01T17:15:51Z by http://timestamp.digicert.com covers entry #51: TSA signature valid (signer: CN=DigiCert SHA256 RSA4096 Timestamp Responder 2026 1,O=DigiCert\, Inc.,C=US); chain not checked (pass --tsa-ca <CA bundle> to validate it)
       truncation: entries up to #51 are anchored by the case log (run_finished); 1 entry after it (timestamp_obtained) cannot be proven complete
       outputs: 126 verified of 127 recorded (sha256), 1 skipped
       not re-hashed: logs/timestamp-00051.tsr (RFC 3161 token: checked by the timestamp verification)
   ```

**Ce qu'elle écrit :** `timestamp-<SEQ>.tsr` (le jeton RFC 3161) et `timestamp-<SEQ>.json` dans le dossier des
journaux, et l'entrée `timestamp_obtained` dans `audit.jsonl`.

**Comment lire le résultat :** le code de sortie 0 signifie que l'horodatage a été obtenu et journalisé. Le code de
sortie 1 signifie que l'autorité n'a pas pu être jointe ; rien n'a changé, réessayez plus tard. Le code de sortie 3
signifie que le journal manque ou est cassé ; aucun horodatage n'est ajouté à un journal dont la chaîne est rompue. L'horodatage prouve
quand le journal de vérification existait. Il n'est qualifié au sens d'eIDAS que si l'adresse de la TSA est celle
d'un prestataire de services de confiance qualifié (QTSP) inscrit sur une liste de confiance de l'UE ; l'adresse par
défaut (DigiCert) n'en est pas un (*to be verified* : à vérifier avec un avocat pour chaque dépôt).

## Autres commandes

| Commande | Ce qu'elle fait |
| --- | --- |
| `rv-hub self-test` | Contrôle chaque algorithme d'empreinte avec des valeurs de test publiées. |
| `rv-hub update-check` | Vous dit si une version plus récente de RV Hub est publiée. Elle prévient seulement : rien n'est téléchargé. `RV_NO_UPDATE_CHECK=1` la désactive. |
| `rv-hub install TOOL` | Installe ou met à jour un outil Rakvor (ou `rv-hub install rv-hub`, RV Hub lui-même) depuis sa dernière version : le SHA-256 de l'installateur doit correspondre à `SHA256SUMS` et sa signature doit remonter à la racine Rakvor, puis il s'ouvre pour que vous le suiviez. `--download-only` s'arrête après les contrôles et affiche le chemin de l'installateur. Chaque étape va dans le journal de session ; `RV_NO_UPDATE_CHECK=1` la désactive. |
| `rv-hub describe --json` | Affiche la description propre de RV Hub (schéma `rakvor.describe/1`). Elle ne lit ni n'écrit rien. |

## Codes de sortie

| Code | Signification | Renvoyé par |
| --- | --- | --- |
| 0 | `tools` : aucune mauvaise signature ; `case` : résumé affiché ; `launch` : l'outil a démarré ; `verify` : aucun constat de gravité haute ; les commandes de journaux : tout ce qui est contrôlé est intact. | toutes les commandes |
| 1 | Erreur d'exécution : le journal de session ne peut pas être écrit, un outil non installé ou qui n'a pas pu démarrer (`launch`), journal de l'affaire verrouillé, sortie impossible à écrire, un `--tsa-ca` ou certificat de signature illisible, TSA injoignable (`timestamp` seulement), pas un dossier d'affaire (`case`, `verify-case`), un autotest échoué, ou une vérification de version impossible. Pour `install` : désactivé, un téléchargement échoué, ou l'installateur annulé ou en échec. | toutes les commandes sauf `describe` |
| 2 | Erreur d'utilisation : option inconnue ou mauvaise valeur, nom d'outil inconnu ou dossier qui n'est pas une affaire (`launch`), un dossier qui n'existe pas (`case`), un dossier qui n'est pas un dossier d'affaire ou `--case` d'une autre affaire (`verify`). Pour `install` : un outil que RV Hub n'installe pas. | toutes les commandes |
| 3 | `tools` : un exécutable signé sous une autre racine ou avec une signature qui ne se vérifie pas ; `launch` : refusé (non signé par Rakvor sans `--yes-untrusted`, ou modifié depuis qu'il a été listé) ; `verify` : au moins un constat de gravité haute ; un journal cassé, un contrôle d'affaire échoué, ou (pour `update-check`) une version plus récente. Pour `install` : l'installateur refusé (SHA-256 différent de celui de `SHA256SUMS`, ou non signé sous la racine Rakvor). | `tools`, `launch`, `verify`, `verify-log`, `verify-case`, `timestamp`, `update-check`, `install` |
| 130 | Annulé avec Ctrl+C : l'annulation est dans le journal d'audit. | `verify` |

## Où vont les sorties

```mermaid
flowchart TB
    D["%LOCALAPPDATA%\Rakvor\RV Hub (or RV_HUB_DATA_DIR)"] --> S["logs/SESSION-ID/<br/>audit.jsonl · audit.log · environment.json"]
    D --> ST["settings.json<br/>added folders · recent cases · interface language"]
    C["--case-dir CASE"] --> RUN["runs/rv-hub/&lt;RUN-ID&gt;/"]
    RUN --> L["logs/<br/>audit.jsonl · audit.log · hashes.csv · environment.json · timestamp-SEQ.tsr/.json"]
    RUN --> R["reports/<br/>statistics.json/.LANG.html/.LANG.pdf · items/NNNNN-name/"]
    C --> CJ["case-log.jsonl<br/>run_started · run_finished"]
```

`tools` et `launch` n'écrivent que le journal de session du hub ; `case` n'écrit rien. `verify` écrit son exécution dans le dossier de
l'affaire, sous `<CASE>/runs/rv-hub/<RUN-ID>/`, et ne se replie sur `--out` que quand le journal de l'affaire lui-même
est cassé. Gardez le dossier de l'affaire entier : le dossier des journaux de chaque exécution consigne ce qui a été contrôlé.
