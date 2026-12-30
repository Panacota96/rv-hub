> La version de référence est la version anglaise ([usage-gui.md](usage-gui.md)) ; cette traduction la suit.

# Utiliser l'application de bureau (Windows 10/11)

Lancez **RV Hub** depuis le menu Démarrer (« Rakvor ») ou double-cliquez sur `rv-hub-gui.exe` (zip portable).
L'application fonctionne aussi sur des machines virtuelles sans pilote graphique (rendu logiciel).
`rv-hub-gui.exe --case-dir E:\CASE-014`, ou un dossier d'affaire déposé sur l'icône, ouvre cette affaire au démarrage.

Une fenêtre, trois onglets : **Outils** (quels outils Rakvor sont installés et dignes de confiance), **Affaire** (ce
qui a été fait et ce qui reste à faire) et **Vérifier** (vérification de toute l'affaire). La langue de l'interface
(English, Español, Français) se choisit en haut à droite et change tous les libellés d'un coup ; elle est indépendante
de la langue des rapports. Ce que fait chaque bouton et ce qu'il écrit, tâche par tâche :
[quick-guide.fr.md](quick-guide.fr.md).

```mermaid
flowchart LR
    T["Tools<br/>cards · signature badges · Launch"] -->|Launch on the open case| X[["tool GUI --case-dir CASE"]]
    C["Case<br/>open / create · evidence · runs · suggestions"] -->|one-click suggestion| X
    C -->|Create case| H[["rv-hashinv GUI --case-dir EMPTY"]]
    V["Verify<br/>options · progress · results"] -->|writes only runs/rv-hub/RUN-ID| K[("case folder")]
    X --> K
    H --> K
    K -->|Refresh, or window regains focus| C
```

## Mode d'emploi (aide intégrée)

Chaque onglet a un bouton **Mode d'emploi** dans la barre du haut, à côté des boutons d'onglet. Il ouvre un panneau
au-dessus de la fenêtre avec l'aide de l'onglet courant : à quoi il sert, les étapes dans l'ordre, un tableau de chaque
champ et bouton (son libellé tel qu'affiché, ce qu'il signifie, s'il est obligatoire et, s'il est facultatif, sa
valeur par défaut, quoi saisir, ce qui le rend invalide), ce que l'onglet écrit et où, et le chemin du guide complet
dans le dossier d'installation (`docs\quick-guide.fr.md`, dans la langue de l'interface). La liste des écrans en haut
du panneau passe à l'aide d'un autre onglet. **Fermer** ou Échap le ferme. Dans le formulaire, les champs
obligatoires se terminent par ` *`, et le survol d'un champ affiche la même signification. L'ouverture, le changement
et la fermeture du panneau sont enregistrés dans le journal de session (`ui_help_opened`, `ui_help_screen_selected`,
`ui_help_guide_opened`, `ui_help_closed`). Le même texte, généré depuis les mêmes données, est dans
[quick-guide.fr.md](quick-guide.fr.md) (« Aide intégrée »).

Pour chaque demande, `ui_help_guide_opened` consigne le chemin et un résultat (`result`). Si la vérification
du chemin échoue, `refused` indique qu’aucun processus n’a été lancé. Si le lecteur ne démarre pas, `launch_failed`
inclut l’erreur système dans `error` et le panneau affiche un message. Ce message disparaît si la tentative suivante
réussit. `launch_requested` indique que le système a accepté la demande. Cela ne confirme pas l’affichage du guide.

```mermaid
flowchart LR
    B["Mode d'emploi<br/>(barre du haut, chaque onglet)"] --> P["Panneau d'aide<br/>onglet courant"]
    P --> S["à quoi il sert · étapes"]
    P --> F["tableau des champs<br/>libellé · sens · obligatoire/défaut · saisie · invalide si"]
    P --> O["sorties<br/>runs/rv-hub/RUN-ID · journal de session"]
    P --> G["docs\quick-guide*.md<br/>dans le dossier d'installation"]
    D[("i18n/LANG.json<br/>section help")] --> P
    D --> Q["tableaux du guide rapide<br/>(générés, testés)"]
    D --> T["texte au survol et * sur<br/>les champs obligatoires"]
```

## Outils

![Onglet Outils](images/hub-tools.png)

Une fiche par outil trouvé dans les programmes installés, `%LOCALAPPDATA%\Programs\Rakvor`, le `PATH` et les dossiers
que vous ajoutez. Un outil connu (rv-triage, rv-hashinv, rv-pdfauth, rv-imgauth, rv-rsmf, rv-certcheck, rv-mailauth,
rv-avauth, rv-timeline, rv-report) qui n'est pas trouvé est affiché grisé comme *non installé*. La fiche de RV Triage
porte la mention *collecte — s'exécute sur la machine suspecte* : son bouton Lancer l'ouvre sans argument, jamais sur
l'affaire ouverte (il s'exécute sur la machine collectée, depuis un support amovible ; enregistrez son paquet avec
RV HashInv). Chaque fiche montre la version, où l'outil a été trouvé, le chemin d'installation et le badge de signature
de l'exécutable de la GUI :

| Badge | Signification | Lancement |
| --- | --- | --- |
| vert **Signé Rakvor** | signature Authenticode valide qui remonte à la racine Rakvor | démarre aussitôt |
| orange **Non signé** | pas de signature (par ex. une version de développement) | demande d'abord, en indiquant le risque |
| rouge **Signé par une autre racine** | signé, mais pas publié par Rakvor | demande d'abord, en indiquant le risque |
| rouge **Signature invalide** | modifié après la signature, ou endommagé | demande d'abord, en indiquant le risque |
| gris **Signature non vérifiée** | pas Windows, ou le fichier n'a pas pu être contrôlé | demande d'abord, en indiquant le risque |

**Lancer** ouvre l'outil sur l'affaire ouverte (`--case-dir`). Sans affaire ouverte, il l'ouvre sans affaire, après
avoir demandé. RV Triage (collecte) s'ouvre toujours sans argument, même avec une affaire ouverte. L'exécutable est
haché et sa signature recontrôlée au lancement ; s'il a changé depuis l'établissement de la liste, la question est
reposée ou le lancement est refusé (actualisez la liste).

**Dossiers portables** : un champ texte, *Parcourir…* (Windows) et **Ajouter** ajoutent par ex. une version
décompressée sur une clé USB, **Retirer** en retire un ; **Actualiser** cherche à nouveau. Les dossiers ajoutés sont
mémorisés. **Rechercher les nouvelles versions (tous les outils Rakvor)** demande à github.com la dernière version de
chaque outil ; la vérification elle-même ne télécharge rien (les boutons d'installation et de mise à jour ci-dessous
ne téléchargent qu'au clic).

**Installer la dernière** (un outil non installé) et **Mettre à jour vers X.Y.Z** (une version plus récente a été
trouvée) ouvrent d'abord un dialogue de confirmation : le titre et l'id de l'outil, la version à installer (et la
version installée pour une mise à jour), la page de la version et ce qui va se passer (télécharger `setup.exe` et
`SHA256SUMS` depuis github.com, vérifier le SHA-256 et la signature Rakvor, puis ouvrir l'installateur habituel, où
vous acceptez la licence), et ce qu'un résultat positif ne prouve pas (`SHA256SUMS` vient de la même version,
donc un compte GitHub ou une clé de signature compromis passent les deux vérifications ; la signature ne dit pas
quel outil ni quelle version ; la révocation n'est pas vérifiée). **Installer** continue (enregistré avant tout
téléchargement ; s'il ne peut pas l'être, rien ne démarre), **Annuler** ou Échap arrête (aussi enregistré) ; la liste est actualisée à la fin de l'installateur. **Mettre à jour RV
Hub**, à côté de la ligne de nouvelle version en haut, demande de la même façon, puis ferme le hub pour que
l'installateur puisse le remplacer. Sur une carte atténuée *non installé*, le contrôle d'installation garde toute
son intensité : **Installer la dernière** ; désactivé avec *Vérification de la dernière version…* pendant la
vérification ; la raison et **Réessayer** si la vérification a échoué ; ou une note indiquant que l'installation
depuis le hub est désactivée (cochez *Rechercher les nouvelles versions* pour la réactiver). Les contrôles sont
dans [usage.fr.md](usage.fr.md) (2.7).

Pendant que la liste des outils est établie (au démarrage) ou actualisée (après une installation, **Actualiser** ou
un dossier ajouté), aucune carte ne propose d'installer ni de mettre à jour : une carte dont on ne sait pas encore
si l'outil est installé indique *Recherche des outils installés…*, et le bouton **Installer** du dialogue attend
que la liste soit connue. L'installation de la version déjà installée (ou d'une plus ancienne) est refusée et
enregistrée (`install_not_needed`), comme le fait `rv-hub install`. Quand une version est listée avant que ses
fichiers ne soient téléversés (`SHA256SUMS` ou `setup.exe` répond HTTP 404), l'avis indique que les fichiers de la
version ne sont pas encore publiés : réessayez dans quelques minutes.

Les messages (un outil démarré, une installation terminée, une erreur) apparaissent dans un avis sous les onglets.
Un avis long revient à la ligne à la largeur de la fenêtre ; **Fermer**, à côté, le ferme.

## Affaire

![Onglet Affaire](images/hub-case.png)

- **Ouvrir** un dossier d'affaire (le dossier avec `case.json`) : saisissez-le ou collez-le, utilisez *Parcourir…*,
  choisissez une des affaires **Récents**, ou déposez le dossier sur la fenêtre (dans n'importe quel onglet).
- **Créer une affaire** lance rv-hashinv sur un dossier vide (ou nouveau) : l'outil d'enregistrement crée `case.json`.
  RV Hub n'écrit jamais `case.json` lui-même.
- L'en-tête affiche l'identifiant de l'affaire, la juridiction (fiche de possession) et un contrôle rapide de la chaîne
  du journal de l'affaire.
- **Scellés** : identifiant, fichier, taille et les outils dont les exécutions ont examiné chaque élément. Une affaire
  encore sans scellé ajoute « Collecté avec RV Triage ? Enregistrez le dossier de son paquet avec RV HashInv. »
- **Exécutions** : outil, identifiant d'exécution, heure (UTC), constats Haut / Moyen / Bas / Info, horodatage
  (obtenu, en attente, désactivé) et état. Une exécution où une vérification de cette session a trouvé un problème
  l'indique ici jusqu'à ce que le même contrôle n'en trouve plus.
- **Constats par gravité** sur toutes les exécutions, et tout **problème** rencontré à la lecture du dossier. Un journal
  de l'affaire rompu est indiqué en premier, en rouge.
- **Copies des scellés dans** (facultatif) : le dossier où sont maintenant les scellés, quand ils ne sont plus à leur
  chemin enregistré. Les suggestions qui dépendent du contenu d'un fichier (un `.txt` qui est un export WhatsApp, un
  fichier dont le contenu est un PDF, une image ou un courriel, un `.msg` Outlook dont la classe de message indique un
  courriel ou Teams) l'y cherchent par nom de fichier, comme `rv-hub case --evidence-dir`. C'est la même valeur que le
  dossier de recalcul de l'onglet Vérifier ; un dossier qui n'existe pas est refusé.
- **Étapes suivantes suggérées**, chacune avec sa raison et un bouton qui ouvre en un clic l'outil suggéré sur
  l'affaire. RV Timeline est suggéré quand des exécutions de deux outils ou plus sont terminées et que l'affaire n'a pas
  de chronologie plus récente qu'elles (dans la capture il n'est pas installé, donc la ligne le dit au lieu d'offrir le
  bouton). Quand le journal de l'affaire est rompu, aller à **Vérifier** est la première étape. Pour un horodatage en
  attente, chaque exécution affiche la commande à lancer une fois en ligne
  (`<outil> timestamp "<exécution>\logs"`) avec un bouton **Copier la commande**.

La vue est en lecture seule : rien n'est modifié dans le dossier de l'affaire. Elle est relue avec **Actualiser** et
chaque fois que la fenêtre reprend le focus (par exemple après la fermeture d'un outil qui a ajouté une exécution).

## Vérifier

Les options de `rv-hub verify` : le dossier de l'affaire (suit l'affaire ouverte), *recalculer l'empreinte des scellés
enregistrés* (avec un dossier facultatif où sont maintenant les copies, partagé avec l'onglet Dossier), le contrôle
croisé (demander à l'outil installé et signé par Rakvor de chaque exécution de vérifier aussi ses journaux), l'**AC de
l'horodatage** (`--tsa-ca` : racines PEM ou DER ; avec elle, le jeton d'horodatage de chaque exécution est aussi
contrôlé pour une chaîne de certificats de la TSA jusqu'à ces racines au genTime du jeton ; sans elle, la signature de
la TSA est contrôlée et la chaîne est indiquée comme non contrôlée ; un paquet illisible est refusé avant le début de
l'exécution), 1 ou 2 algorithmes d'empreinte, la langue des rapports, l'expert et la référence de l'affaire, et la
section confiance (horodatage, certificat de signature des PDF et mot de passe — en mémoire seulement — et la fiche de
possession). Le chemin du certificat de signature est appliqué (et enregistré une fois) quand vous quittez le champ
ou appuyez sur Entrée : un chemin avec des espaces peut être saisi tel quel.

**Lancer la vérification** affiche la progression, le temps écoulé (toujours en mouvement), le temps restant estimé et
**Annuler**. Fermer la fenêtre pendant une vérification demande aussi son annulation. La fenêtre reste ouverte
jusqu'à ce que les rapports partiels et le journal d'audit soient complets (une demande d'horodatage en cours peut
prendre jusqu'à 15 secondes, et un fichier sur un stockage qui ne répond pas, davantage). Si la vérification
elle-même échoue ou si le journal de l'affaire ne peut pas être complété, l'erreur s'affiche et il faut refermer la fenêtre.
L'annulation n'interrompt pas le contrôle croisé. Le hub attend jusqu'à 120 secondes que la commande `verify-log`
de l'outil en cours se termine. Une installation encore en cours de contrôle quand la fermeture commence
s'arrête avant le démarrage de son installateur.
Le tableau des résultats a une ligne par élément — le journal de l'affaire, chaque exécution, chaque
fichier de scellé recalculé — avec son résultat (ok, attention, problème) et ses constats par nom (le code
est dans l'infobulle). Au-dessus, une ligne indique le pire résultat et nomme les éléments concernés, suivie des
constats par gravité, de l'état de l'horodatage et du dossier des résultats. Une ligne verte signifie que ces contrôles
n'ont trouvé aucun problème, pas que l'affaire est authentique. La ligne est orange
quand tous les éléments n'ont pas été vérifiés ou que certains contrôles n'ont pas pu être faits, et les lignes suivantes
disent ce qui n'a pas été contrôlé. L'onglet Affaire continue de nommer les éléments avec un problème jusqu'à ce qu'ils
soient vérifiés sans problème, tant que l'application est ouverte. **Ouvrir le rapport** ouvre la page de statistiques dans
la langue des rapports ; **Ouvrir le dossier de l'exécution** ouvre ce dossier : `<case>/runs/rv-hub/<RUN-ID>`, ou le
dossier de sortie quand le journal de l'affaire est rompu, car on n'écrit jamais dans une affaire rompue.

## Ce que l'application enregistre

Chaque action est écrite, avec son heure (`at_utc`), dans le journal de session du hub
(`%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\audit.jsonl`, une chaîne d'empreintes). Les options de Vérifier vont
aussi dans le journal d'audit de l'exécution de vérification elle-même, comme dans chaque outil Rakvor.

| Action | Journalisée comme |
| --- | --- |
| Changer d'onglet / de langue de l'interface | `ui_tab_selected`, `ui_interface_language_changed` |
| Actualiser les outils, ajouter / retirer un dossier | `ui_tools_refreshed`, `ui_tools_listed`, `ui_folder_added`, `ui_folder_removed` ; `discovery_failed` si la recherche des outils s'arrête sans résultat |
| Lancer | `ui_launch_clicked`, puis le `tool_launched` du cœur (outil, version, SHA-256 de l'exe, signature, affaire, pid) |
| Confirmer un outil non fiable | `ui_launch_untrusted_confirmed`, puis le `tool_untrusted_confirmed` du cœur |
| Confirmer un lancement sans affaire / annuler le dialogue | `ui_launch_without_case_confirmed`, `ui_launch_cancelled` |
| Ouvrir / actualiser / fermer une affaire, créer une affaire | `ui_case_opened`, `ui_case_refreshed`, `ui_case_closed`, `ui_create_case_clicked` |
| Régler le dossier des scellés dans l'onglet Dossier | `ui_case_evidence_dir_changed` (et `ui_evidence_dir_changed` dans la vérification suivante) |
| Changer une option de Vérifier | `ui_rehash_changed`, `ui_crosscheck_changed`, `ui_tsa_ca_changed`, `ui_hash_selection_changed`, … |
| Lancer / annuler une vérification | `ui_verify_started` (+ `ui_start_clicked` dans l'exécution), `ui_cancel_clicked` ; `verify_interrupted` si la vérification s'arrête sans résultat |
| Fermer la fenêtre pendant une vérification | `ui_window_close_requested` une seule fois dans le journal de session. Dans l'exécution, `run_cancelled` si l'annulation est détectée pendant le traitement des éléments, puis `run_finished` |
| Ouvrir le rapport / le dossier de l'exécution | `ui_report_opened`, `ui_run_folder_opened` |
| Installer ou mettre à jour un outil, mettre à jour le hub | `ui_install_clicked` (le dialogue s'ouvre), `ui_install_confirmed` ou `ui_install_cancelled`, `ui_release_check_retried` (**Réessayer**), puis les étapes `install_*` du cœur (URL, taille, SHA-256, correspondance de la somme, signature, pid, code de sortie, nettoyage) ; `install_handed_over`, `hub_closing_for_update` ; `install_left_running` quand la fenêtre se ferme pendant l'installateur d'un outil ; `install_interrupted` quand le résultat d'une installation est inconnu |

## Réglages

Les dossiers ajoutés, les affaires récentes et la langue de l'interface sont enregistrés dans `settings.json` dans le
dossier de données du hub (`%LOCALAPPDATA%\Rakvor\RV Hub` ; à changer avec `RV_HUB_DATA_DIR`). Quand ce dossier ne peut
pas être écrit, un dossier du répertoire temporaire est utilisé et la fenêtre le dit ; quand aucun ne peut l'être, les
réglages ne durent que la session. Quand aucun journal de session ne peut être créé, le lancement des outils est
désactivé (il doit être audité).

## Mêmes résultats que la ligne de commande

L'onglet Vérifier appelle le même moteur que `rv-hub verify` ; `environment.json` enregistre `"frontend": "gui"`.
