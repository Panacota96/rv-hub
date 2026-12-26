> La version de référence est la version anglaise ([usage.md](usage.md)) ; cette traduction la suit.

# Guide d'utilisation : du premier lancement à une affaire vérifiée

C'est le guide complet pour un expert qui utilise RV Hub. Il parcourt une affaire : contrôler les outils, ouvrir
l'affaire, lancer les outils, lire le tableau de bord, vérifier toute l'affaire et lire le résultat. Les listes
d'options ne sont pas répétées ici :

- les six tâches courantes en bref, chaque bouton de la GUI et les codes de sortie : [quick-guide.fr.md](quick-guide.fr.md) ;
- chaque commande, option, valeur par défaut, exemple et code de sortie : [usage-cli.md](usage-cli.md) (généré depuis `--help`) ;
- l'application de bureau, onglet par onglet : [usage-gui.fr.md](usage-gui.fr.md) ;
- ce que le hub lit et écrit dans une affaire : [case-folder.md](case-folder.md) ;
- pourquoi chaque contrôle fonctionne : [theory.md](theory.md) ; valeur juridique et limites : [admissibility.md](admissibility.md) ;
- installer et vérifier le hub : [installation.fr.md](installation.fr.md).

```mermaid
sequenceDiagram
    autonumber
    actor X as Examiner
    participant H as RV Hub
    participant I as rv-hashinv (intake)
    participant A as analysis tools
    participant C as Case folder
    X->>H: tools (signatures)
    X->>H: Create case on an empty folder
    H->>I: rv-hashinv-gui --case-dir CASE (logged in the session log)
    I->>C: case.json, registry E0001…, runs/rv-hashinv/RUN
    X->>H: case (dashboard, suggestions)
    H->>A: launch rv-pdfauth / rv-imgauth / … --case-dir CASE
    A->>C: runs/<tool>/RUN, case-log entries
    X->>H: verify --rehash
    H->>C: reads everything, asks each tool verify-log
    H->>C: runs/rv-hub/RUN + 2 case-log entries
    H-->>X: exit 0, or the findings to explain
```

## 1. Avant de commencer

| Contrôle | Pourquoi | Comment |
| --- | --- | --- |
| Le hub est la version publiée authentique | « Comment savez-vous ce que vous avez exécuté ? » | [installation.fr.md](installation.fr.md) étapes 2–4 et 6 |
| Travailler sur des **copies de travail vérifiées** des scellés | Les outils sont en lecture seule par logiciel, ce ne sont pas des bloqueurs d'écriture | Outil d'image + bloqueur d'écriture ; notez le modèle et le numéro de série |
| Poste Windows pour la vérification | Les signatures ne sont contrôlées que sous Windows | Ailleurs chaque outil est *not checked* et le contrôle croisé n'a aucun outil signé à interroger |
| Les outils de l'affaire sont installés et signés | Le contrôle croisé en a besoin | `rv-hub tools --check-signatures` |
| Horloge | Chaque journal utilise l'horloge du poste | Vérifiez la synchronisation de l'heure Windows |
| Horodatage | TSA en ligne par défaut pour `verify` | `--no-timestamp` hors ligne, puis `rv-hub timestamp` ; `--tsa-url` pour une TSA qualifiée |

## 2. Déroulé

L'exemple utilise l'affaire d'exemple de [`examples/sample/`](../examples/README.md) (`SAMPLE-1`, juridiction
colombienne) : un vrai dossier d'affaire produit par rv-hashinv, rv-pdfauth, rv-imgauth et rv-rsmf. Les sorties
ci-dessous viennent d'exécutions réelles de la version actuelle ; les chemins sont raccourcis.

### 2.1 Contrôler les outils

```powershell
rv-hub tools --check-signatures
```

Le tableau liste chaque outil avec sa version, sa source (`registry`, `install folder`, `PATH`, `folder`), l'état de sa
signature et son dossier ; `--check-signatures` ajoute une ligne par exécutable avec son code de constat. Ce qu'il faut
regarder :

- chaque outil que vous utiliserez est `TOOL_SIGNED_RAKVOR` ;
- `+builtin` / version `-` : cette version n'a pas de `describe` (ou n'a pas été lancée car non signée par Rakvor) ; la
  version et les entrées de chaque outil viennent de son propre `<tool> describe --json` (`rakvor.describe/1`), et
  `rv-hub describe --json` décrit le hub de la même façon (il ne prend pas `--case-dir` : il ne lit rien) ;
- l'avertissement *« installed under the AppId shared by RV PDFAuth and RV ImgAuth 0.2.0 »* : réinstallez RV PDFAuth
  si vous avez installé RV ImgAuth 0.2.0 après lui ;
- code de sortie 3 : un exécutable est signé sous une autre racine ou sa signature est cassée. N'utilisez pas cette
  copie.

Gardez l'inventaire avec l'affaire : `rv-hub tools --json > D:\cases\CASE-2026-014\..\tools-2026-11-05.json`
(gardez-le à côté de l'affaire, pas dedans : le hub n'ajoute jamais de fichier à une affaire hors de son propre
dossier d'exécution, et vous non plus ne devriez pas).

Une copie portable sur une clé USB : `rv-hub tools --add-folder E:\rakvor-portable` (pour cet appel ; `verify` prend
la même option pour son contrôle croisé), ou *Outils → Dossiers portables* dans la GUI (mémorisé).

### 2.2 Créer l'affaire (enregistrement)

Le hub ne crée jamais d'affaire. Dans la GUI, *Affaire → Créer une affaire* sur un dossier vide y lance rv-hashinv ;
en ligne de commande :

```powershell
rv-hub launch rv-hashinv --case-dir D:\cases\CASE-2026-014
```

rv-hashinv s'ouvre avec le dossier de l'affaire prérempli ; enregistrez-y les scellés (voir le guide d'utilisation de
rv-hashinv). Le journal de session du hub enregistre `tool_launched` avec le SHA-256 de l'exécutable et le pid.

Un outil d'analyse sur un dossier sans `case.json` est refusé (sortie 2) : *« is not a case folder yet (no
case.json): open it with the intake tool first »*.

### 2.3 Lire l'affaire

```powershell
rv-hub case --case-dir D:\cases\CASE-2026-014
```

```text
Case SAMPLE-1  jurisdiction: Colombia  created: 2026-10-29T11:00:57.077Z
  D:\cases\CASE-2026-014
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

Les chiffres viennent du propre `statistics.json` des outils, tels quels : c'est un résumé, pas une vérification. Une
suggestion est une invitation, pas un constat. Seules les exécutions terminées comptent comme ayant examiné un
élément. Un fichier `.txt` n'est suggéré à rv-rsmf que si son contenu est un export WhatsApp. Les courriels (`.eml`,
`.mbox`, ou un fichier qui commence par un bloc d'en-têtes de courriel) sont suggérés à rv-mailauth. Un `.msg` Outlook
suit sa classe de message : un courriel (`IPM.Note…`) va à rv-mailauth, un message Teams exporté par Purview
(`IPM.SkypeTeams.…`) à rv-rsmf ; quand la classe ne peut pas être lue (un fichier endommagé ou absent) ou en est une
autre, les deux sont suggérés avec la raison « le type de fichier est ambigu » (`msg_ambiguous`) : ouvrez-le avec
l'outil qui convient. Quand les scellés ne sont plus à leur chemin enregistré, indiquez leur dossier pour que le hub
puisse regarder dedans : `rv-hub case --case-dir D:\cases\CASE-2026-014 --evidence-dir F:\copies`
([theory.md B10](theory.md#b10-the-dashboard-and-the-suggestion-rules)). rv-timeline lit le dossier de l'affaire,
jamais un fichier de scellé. Il est suggéré dès que des exécutions terminées de deux outils d'enregistrement ou
d'analyse ou plus existent et qu'aucune exécution terminée de rv-timeline n'a commencé après la fin de la plus récente
(`timeline_not_built`, ou `timeline_outdated` avec les exécutions que la chronologie ne couvre pas). Les propres
exécutions de vérification de RV Hub ne comptent pas, et une affaire avec des exécutions de moins de deux de ces outils
ne reçoit pas de suggestion de chronologie. Dans l'exemple, les exécutions de quatre outils sont terminées et il n'y a
pas encore de chronologie. Décidez vous-même ; ignorer une suggestion n'a aucun effet sur l'affaire.

### 2.4 Lancer les outils d'analyse

```powershell
rv-hub launch rv-pdfauth --case-dir D:\cases\CASE-2026-014
```

Avant le démarrage, le hub calcule l'empreinte de l'exécutable de la GUI (ce doit être celui qui vient d'être
inventorié) et recontrôle sa signature. Un outil non signé par Rakvor est refusé (sortie 3) sauf avec
`--yes-untrusted` ; la confirmation est enregistrée avant le démarrage de l'outil, et un refus aussi. Signalez comme
telle une exécution faite avec une version non fiable.

Dans la GUI : *Lancer* sur la fiche d'un outil, ou le bouton d'une suggestion. Un outil non fiable, ou un lancement
sans affaire ouverte, demande d'abord.

### 2.5 Vérifier toute l'affaire

```powershell
rv-hub verify --case-dir D:\cases\CASE-2026-014 --rehash --evidence-dir F:\copies --actor "Ana Ruiz"
```

Sur l'exemple (Linux, donc aucun outil signé pour le contrôle croisé ; sans horodatage) :

```text
DONE  run 20261105T103427Z-706d96
  items: 10  bytes: 69404  errors: 0  elapsed: 0.3 s
  findings: high 0, medium 0, low 0, info 8
  codes: CROSSCHECK_UNAVAILABLE, RUN_LOG_INTACT
  timestamp: off
  report: case/runs/rv-hub/20261105T103427Z-706d96/reports/statistics.en.html
  logs:   case/runs/rv-hub/20261105T103427Z-706d96/logs
  case:   SAMPLE-1 (run recorded in the case log) | runs 4 (intact 4, broken 0, outputs changed 0, not in case log 0) | evidence re-hashed 5 (match 5, differ 0, missing 0) | cross-check agree 0, disagree 0, not done 4
```

Dix éléments : le journal de l'affaire, les quatre exécutions, les cinq fichiers de scellés. Code de sortie 0.

- `--rehash` relit chaque fichier de scellé enregistré ; `--evidence E0001,E0002` en choisit certains. Sans lui, seule
  l'empreinte du registre lui-même est contrôlée.
- `--evidence-dir` indique au hub où sont maintenant les copies, quand elles ne sont pas à leur chemin enregistré
  (cherchées par nom de fichier). L'exemple en a besoin : son registre garde le dossier temporaire où étaient les
  scellés à l'enregistrement.
- Un chemin enregistré sur un autre ordinateur ou un périphérique n'est pas ouvert de lui-même, car c'est l'auteur de
  l'affaire qui l'a écrit. Indiquez son dossier avec `--evidence-dir` si vous faites confiance à cet emplacement ;
  sinon, l'élément est signalé comme manquant, avec ce motif.
- `--crosscheck auto` (par défaut) interroge l'outil installé et signé par Rakvor de chaque exécution.
  `--tool-exe NAME=PATH` utilise un exécutable précis quelle que soit sa signature (enregistré comme substitution).
  `--crosscheck off` l'omet.
- `--lang all` écrit des rapports HTML et PDF en anglais, espagnol et français ; `--sign-cert` signe chaque PDF.

Dans la GUI : l'onglet **Vérifier** a les mêmes options ; *Lancer la vérification*, puis *Ouvrir le rapport*.

### 2.6 Lire le résultat

Commencez par la ligne de résumé, puis le rapport statistique, puis le rapport technique de tout élément qui n'est pas
`ok`.

| Ligne | Signification |
| --- | --- |
| `(run recorded in the case log)` | le journal de l'affaire était intact ; la vérification est liée comme `runs/rv-hub/<RUN-ID>` |
| `(case log broken: not extended)` | le journal de l'affaire a échoué ; rien n'a été ajouté et l'exécution est allée dans `--out` |
| `runs N (intact …, broken …, not in case log …)` | un décompte par dossier d'exécution ; lisez les codes de chaque exécution cassée |
| `evidence re-hashed N (match, differ, missing)` | résultats de `--rehash` |
| `cross-check agree, disagree, not done` | le second avis de l'outil propre à chaque exécution |

La même affaire avec des altérations, issues de `tests/samples/make_tampered.py` (codes attendus dans
[`examples/sample/expected_findings.json`](../examples/sample/expected_findings.json)) :

| Variante | Codes | Sortie |
| --- | --- | :-: |
| propre, `--rehash` | `RUN_LOG_INTACT` ×4 | 0 |
| une ligne du journal de l'affaire modifiée | `CASE_LOG_BROKEN` (les exécutions : aucun code ; le journal de l'affaire ne peut garantir leur longueur) | 3 |
| une entrée d'audit de l'exécution de rv-pdfauth modifiée | `RUN_LOG_BROKEN`, `RUN_LOG_INTACT` ×3 | 3 |
| le dossier de l'exécution de rv-pdfauth supprimé | `RUN_LOG_BROKEN`, `RUN_LOG_INTACT` ×3 | 3 |
| la dernière exécution retirée du journal de l'affaire (rechaîné) | `RUN_NOT_IN_CASE_LOG`, `RUN_LOG_INTACT` ×3 | 3 |
| journal de revue de rv-imgauth réancré | `REVIEW_LOG_BROKEN`, `RUN_LOG_INTACT` ×3 | 3 |
| un octet de `contrato.pdf` modifié, `--rehash` | `EVIDENCE_REHASH_MISMATCH`, `RUN_LOG_INTACT` ×4 | 3 |
| `reports/statistics.json` de l'exécution de rv-pdfauth modifié (son journal d'audit intact) | `RUN_OUTPUT_CHANGED`, `RUN_LOG_INTACT` ×3 (avec `--crosscheck auto` et une version de rv-pdfauth qui ne recalcule pas les sorties, comme la 0.2.1 : aussi `TOOL_VERIFY_DISAGREES`) | 3 |

Le rapport technique d'une exécution cassée dit ce qui a échoué, par ex.
`RUN_LOG_BROKEN: audit.jsonl line 1: entry_hash does not match its content (edited entry)`, ou pour un rapport modifié
`RUN_OUTPUT_CHANGED: output reports/statistics.json: sha256 differs from audit entry #13 (recorded …, now …): edited
or replaced after the run`. Le fait *Recorded outputs re-hashed* de chaque exécution est la ligne `outputs: N verified
of M recorded`. Quand l'outil propre à l'exécution est une version dont le `verify-log` ne recalcule pas les sorties,
il répond *intact* : l'exécution reçoit aussi `TOOL_VERIFY_DISAGREES`, et sa raison et le fait du contrôle croisé
disent pourquoi (`RV Hub found 1 recorded output changed (reports/statistics.json); this release of the tool does not
re-hash the outputs its audit log records (no "outputs:" line in its verify-log), so its "intact" covers the log
only`).

### 2.7 Installer ou mettre à jour un outil depuis RV Hub

Un outil non installé, ou qui a une version plus récente, peut être installé depuis le hub : **Installer la
dernière** ou **Mettre à jour vers X.Y.Z** sur sa carte, **Mettre à jour RV Hub** à côté de la ligne de nouvelle
version, ou `rv-hub install <TOOL>` en ligne de commande. Le hub ne fait jamais confiance au téléchargement seul :
l'installateur doit correspondre au `SHA256SUMS` de la version et être signé sous la racine Rakvor, sinon rien n'est
démarré.

Dans l'application de bureau, chacun de ces boutons demande d'abord. Un dialogue montre le titre et l'id de
l'outil, la version à installer (et, pour une mise à jour, la version installée), la page de la version d'où
viennent les fichiers et ce qui va se passer : `setup.exe` et `SHA256SUMS` sont téléchargés depuis github.com, le
SHA-256 et la signature Rakvor sont vérifiés, puis l'installateur habituel s'ouvre et vous y acceptez la licence
(pour RV Hub lui-même : le hub se ferme après avoir lancé son installateur). Le dialogue dit aussi ce qu'un
résultat positif ne prouve pas (les limites à la fin de cette section). Seul **Installer** continue ; **Annuler**,
Échap ou un clic hors du dialogue le ferme. **Installer** est écrit dans le journal de session
(`ui_install_confirmed`) avant tout téléchargement, et rien ne démarre s'il ne peut pas l'être ; **Annuler** est
aussi enregistré (`ui_install_cancelled`). La ligne de commande n'a pas de dialogue : `rv-hub install` est déjà une commande
explicite.

Sur une carte non installée, le contrôle d'installation est toujours affiché en pleine intensité, même si la
carte est atténuée : **Installer la dernière** quand la vérification des versions a la dernière version ; le même
bouton désactivé avec *Vérification de la dernière version…* pendant la vérification ; la raison et
**Réessayer** (qui relance la vérification) en cas d'échec ; et une note indiquant que l'installation depuis le
hub est désactivée, et comment la réactiver, quand la vérification des versions est désactivée. Pendant que la
liste des outils est établie (démarrage) ou actualisée (après une installation), aucune carte ne propose
d'installer ni de mettre à jour (une carte encore inconnue indique *Recherche des outils installés…*) : tant que la
liste n'est pas connue, une carte pourrait proposer d'installer un outil déjà installé, ou de mettre à jour vers
la version qui vient d'être installée. La version déjà installée (ou une plus ancienne) n'est jamais réinstallée
depuis l'application de bureau : c'est refusé et enregistré (`install_not_needed`), comme le fait `rv-hub install`
sans `--reinstall`. Une version listée avant que ses fichiers ne soient téléversés répond HTTP 404 : l'installation
s'arrête avec `install_failed`, code `not_published`, et le message dit de réessayer dans quelques minutes.

```mermaid
flowchart TD
    A["Installer la dernière / Mettre à jour vers X.Y.Z / Mettre à jour RV Hub<br/>(GUI)"] --> ASK{"dialogue de confirmation :<br/>outil, version, page, étapes"}
    ASK -- "Annuler / Échap" --> NO["ui_install_cancelled<br/>rien n'est téléchargé"]
    ASK -- Installer --> OK["ui_install_confirmed<br/>(écrit d'abord ; s'il ne peut pas l'être, rien ne démarre)"]
    CLI["rv-hub install TOOL<br/>(commande explicite : sans dialogue)"] --> OFF
    OK --> OFF{"vérification des<br/>versions désactivée ?"}
    OFF -- oui --> STOP["rien n'est contacté"]
    OFF -- non --> V["dernière version X.Y.Z<br/>(vérification des versions)"]
    V --> S["GET SHA256SUMS<br/>github.com/Panacota96/TOOL/releases/download/vX.Y.Z"]
    S --> L{"ligne pour<br/>TOOL-X.Y.Z-windows-x64-setup.exe ?"}
    L -- non --> R["install_refused<br/>dossier de téléchargement supprimé"]
    L -- oui --> D["GET de l'installateur dans un nouveau dossier vide<br/>%TEMP%\rv-hub-install-TOOL-ID"]
    D --> H{"le SHA-256 correspond ?"}
    H -- non --> R
    H -- oui --> SIG{"signé sous la<br/>racine Rakvor ?"}
    SIG -- non --> R
    SIG -- oui --> RUN["l'installateur s'ouvre : vous acceptez la licence<br/>(par utilisateur, sans droits d'administrateur)"]
    RUN --> E["code de sortie enregistré, dossier supprimé,<br/>liste des outils actualisée"]
    RUN -. "rv-hub lui-même" .-> Q["RV Hub se ferme pour que l'installateur puisse le remplacer"]
```

```powershell
rv-hub install rv-timeline                    # installer, ou mettre à jour vers la dernière version
rv-hub install rv-hub --download-only         # télécharger et vérifier seulement ; affiche le chemin de l'installateur
```

Chaque étape est dans le journal de session du hub (`install_requested`, `install_downloaded` avec l'URL, la taille et
le SHA-256, `install_checksum_checked`, `install_signature_checked`, `install_launched`, `install_finished` avec le
code de sortie, `install_cleaned`, ou `install_refused` / `install_failed` avec la raison ; `install_interrupted` quand la fenêtre a perdu le suivi d'une installation et que son résultat est inconnu). Les téléchargements vont
seulement dans un nouveau dossier sous le dossier temporaire du système ; aucun dossier d'affaire ni de preuves n'est
touché. L'interrupteur de la vérification des versions (`RV_NO_UPDATE_CHECK=1`, ou *Rechercher les nouvelles
versions* décoché) retire aussi les boutons (une carte non installée le dit à la place) et désactive la commande. Codes de sortie de `install` : 0 installé (ou
vérifié avec `--download-only`), 1 désactivé, téléchargement échoué ou installateur annulé, 2 un outil que le hub
n'installe pas, 3 refusé (somme de contrôle ou signature).

Limites, voulues. Chaque étape est enregistrée avant la suivante : si le journal de session ne peut pas être écrit,
l'installation s'arrête avant le téléchargement suivant ou le démarrage (sortie 1). **Mettre à jour RV Hub** est
désactivé pendant une vérification (la mise à jour ferme le hub) ; si une vérification a commencé pendant le
téléchargement, le hub reste ouvert après avoir démarré l'installateur et vous demande de le fermer plus tard. Quand
le hub se ferme pour sa propre mise à jour, il écrit d'abord `install_handed_over` : l'installateur reste en cours,
son code de sortie n'est pas enregistré, et son dossier de téléchargement est supprimé par une installation
ultérieure au-delà de 24 h. Fermer la fenêtre pendant que l'installateur d'un outil est ouvert écrit
`install_left_running` pour les mêmes raisons. Un téléchargement, redirections comprises, dispose de 15 minutes au
total. Avec `--download-only`, l'installateur est vérifié au téléchargement, pas quand vous le démarrez plus tard :
démarrez-le rapidement, ou relancez la commande.

Ce que montre un contrôle réussi, et ce qu'il ne montre pas. Il montre que l'installateur est le fichier listé dans
le `SHA256SUMS` de cette version et qu'il est signé sous la racine Rakvor. La signature montre que Rakvor l'a signé,
pas quel outil ni quelle version il contient (la version vient de la vérification des versions et du nom du
fichier). Il ne prouve pas que la version elle-même est saine : `SHA256SUMS` vient de la même version, donc
quiconque contrôle le compte GitHub ou la clé de signature passe les deux contrôles. Les contrôles protègent contre
le réseau, les serveurs de téléchargement et un fichier modifié. Un outil déjà à la dernière version (ou plus
récent) n'est pas réinstallé : les boutons ne sont pas affichés, et `rv-hub install` ne fait rien sans
`--reinstall`. La révocation du certificat de signature n'est pas vérifiée (comme pour tout contrôle de signature
du hub), et le verrou couvre le `setup.exe` téléchargé, pas les fichiers d'installation temporaires qu'il
décompresse lui-même.

## 3. Interpréter chaque constat

| Code | Gravité | Que faire |
| --- | --- | --- |
| `CASE_LOG_BROKEN` | high | Trouvez ce qui a changé (le rapport technique le nomme). L'affaire n'est pas prolongée tant que ce n'est pas expliqué et restauré depuis une copie vérifiée ; ne la remettez pas en l'état. |
| `RUN_LOG_BROKEN` | high | On ne peut pas se fier aux rapports de cette exécution tant que ce n'est pas expliqué ; si une copie du dossier de l'exécution existe ailleurs (par ex. la copie de remise), comparez. Relancer l'outil crée une nouvelle exécution ; cela ne répare pas l'ancienne. |
| `REVIEW_LOG_BROKEN` | high | Seule la trace de ce qui a été consulté après l'exécution est en doute ; le journal propre de l'exécution est contrôlé à part. |
| `RUN_NOT_IN_CASE_LOG` | high | Un dossier d'exécution que l'affaire n'a jamais annoncé : copié depuis ailleurs, ou ses entrées du journal de l'affaire retirées. Trouvez son origine. |
| `RUN_OUTPUT_CHANGED` | high | Un rapport, registre ou export de l'exécution n'a plus l'empreinte notée par son journal d'audit (nommé, avec les deux empreintes). N'utilisez pas ce fichier ; comparez avec la copie de remise et expliquez la modification. Le journal propre de l'exécution peut être intact. |
| `TOOL_VERIFY_DISAGREES` | high | Deux implémentations du même contrôle divergent. Quand sa raison dit que la version de l'outil ne recalcule pas les sorties, le `RUN_OUTPUT_CHANGED` du hub sur la même exécution est l'explication : mettez l'outil à jour, puis vérifiez de nouveau. Ne vous fiez pas à l'affaire tant qu'un développeur n'a pas examiné les deux ; signalez-le à l'ingénierie Rakvor avec le dossier de l'exécution. |
| `EVIDENCE_REHASH_MISMATCH` | high | Le fichier trouvé n'est pas identique bit à bit à l'élément enregistré. Vérifiez que `--evidence-dir` pointe vers les bonnes copies ; si c'est le cas, le scellé a changé après l'enregistrement. |
| `EVIDENCE_MISSING` | high | Introuvable ou illisible. Indiquez son dossier avec `--evidence-dir`, ou expliquez où est l'élément. |
| `UNKNOWN_LOG_FORMAT` | medium | Un journal que le hub ne connaît pas ; non contrôlé. Identifiez l'outil qui l'a écrit. |
| `TIMESTAMP_PENDING` | low | Lancez `<tool> timestamp <run>/logs` (ou `rv-hub timestamp` pour une exécution du hub) une fois en ligne. |
| `CROSSCHECK_UNAVAILABLE` | info | Installez l'outil (signé) sur le poste de vérification, ou acceptez que seul le contrôle du hub s'applique ; indiquez-le. |
| `TOOL_CHANGED_SINCE_DISCOVERY` | medium | L'exécutable de l'outil a changé (ou perdu sa signature Rakvor) après sa découverte, il n'a donc pas été lancé. Actualisez l'onglet Outils (ou relancez la CLI, qui redécouvre), contrôlez le nouvel exécutable et vérifiez de nouveau. |
| `RUN_LOG_INTACT` | info | La vérification n'a trouvé aucune entrée modifiée, supprimée ou réordonnée ni aucune sortie enregistrée modifiée. Lisez aussi les autres codes de la même exécution. Pour HashInv, consultez aussi la vérification du transfert ci-dessous. |

La raison de contrôle croisé « same verdict at chain level; this tool's verify-log does not check truncation against
the case log » n'est pas un problème : c'est la différence connue entre outils (rv-hub#21), donnée seulement pour
rv-pdfauth et rv-imgauth (tous les autres outils sont comparés sur le résultat complet), voir
[theory.md B6](theory.md#b6-the-cross-check-rule-two-verdicts).

Texte complet (montre / ne prouve pas) de chaque code : [reports.md](reports.md#finding-codes).

### Vérifier un transfert depuis Triage

Même avec `--rehash`, Hub ne peut revérifier que les éléments enregistrés. Si un fichier manquait à la réception, le journal de HashInv peut être intact alors que le paquet est incomplet. Dans `logs/audit.jsonl` de l’exécution vérifiée, recherchez l’entrée `collection_linked`. Comparez l’identifiant de la collecte, `verification`, `problems` et les décomptes au bordereau de transfert. Conservez les avertissements de Triage. Dans RV Report, suivez la référence de `COLLECTION_OUTPUT_MISSING` jusqu’à la ligne citée. Si le fichier n’a jamais été reçu, aucun élément enregistré ne permet de recalculer son empreinte.

## 4. Horodatages

**L'horodatage est activé par défaut.** À la fin de chaque exécution de `verify`, le hub envoie la tête de sa propre
chaîne (un SHA-256, rien d'autre de l'affaire) à la TSA, par défaut `http://timestamp.digicert.com` (`--tsa-url` pour
une autre, par ex. une TSA qualifiée). Cette requête est le seul accès réseau de `verify` ; `--no-timestamp` ou
`RV_NO_TIMESTAMP=1` la désactive pour les laboratoires hors ligne. Quand la TSA est injoignable, l'exécution se
termine avec `timestamp_pending` ; plus tard :

```powershell
rv-hub timestamp D:\cases\CASE-2026-014\runs\rv-hub\<RUN-ID>\logs
```

Pour chaque jeton qu'enregistre le journal d'audit d'une exécution (et tout fichier de jeton à côté qu'aucune entrée
n'enregistre), le hub contrôle l'empreinte qu'il couvre et la signature CMS de la TSA ; un jeton enregistré dont le
`.tsr` ou le `.json` manque fait échouer la vérification du journal. La chaîne de certificats de la TSA n'est validée
(contraintes de chemin comprises) que par rapport à un paquet d'AC que vous fournissez ; sans lui la sortie dit « chain
not checked ». La révocation n'est jamais contrôlée : établissez-la à part avec des preuves CRL/OCSP couvrant `genTime`
([theory.md B9](theory.md#b9-timestamps-what-the-hub-checks-and-what-it-does-not)) :

```powershell
rv-hub verify --case-dir D:\cases\CASE-2026-014 --tsa-ca C:\certs\tsa-roots.pem
rv-hub verify-log D:\cases\CASE-2026-014\runs\rv-hub\<RUN-ID>\logs --tsa-ca C:\certs\tsa-roots.pem
```

`verify-case` contrôle aussi la signature de la TSA, et la chaîne avec `--tsa-ca`.

## 5. Vérifier un journal, la trace propre du hub, une affaire rapidement

```powershell
rv-hub verify-log D:\cases\CASE-2026-014\runs\rv-hub\<RUN-ID>\logs      # chain, timestamps, review log, truncation
rv-hub verify-log "$env:LOCALAPPDATA\Rakvor\RV Hub\logs\<SESSION-ID>"   # a hub session log
rv-hub verify-case D:\cases\CASE-2026-014                               # quick, write-free case check
python3 tests\verify_chain.py D:\cases\CASE-2026-014\runs\rv-hub\<RUN-ID>\logs   # independent check
```

Un chemin sur un partage réseau a été écrit par la personne qui a créé l'affaire : aucun outil ne l'ouvre de lui-même.
`verify-case` le nomme et ne l'ouvre qu'avec `--allow-network-paths`. Une exécution qui prend ses éléments dans le
registre s'arrête et indique lequel est concerné : ajoutez ce fichier, ou son dossier, aux entrées. `verify-log` sans
`--tsa-ca` affiche `truncation not excluded`, car n'importe qui peut créer un horodatage.

`verify-log` sur une exécution d'une affaire affiche aussi la ligne de troncature, par ex.
`truncation: the final entry #47 is anchored by the case log (run_finished)`. Sur un journal de session, il indique
`truncation not detectable without a timestamp or case record`. `verify-case` diffère de `verify` sur un point qui
compte : il signale un dossier d'exécution non annoncé comme un avertissement (sortie 0), là où `verify` lève
`RUN_NOT_IN_CASE_LOG` (sortie 3) ([case-folder.md](case-folder.md#verify-and-verify-case)).

## 6. Dépannage

### Codes de sortie

| Code | `verify` | `tools` | `case` | `launch` |
| :-: | --- | --- | --- | --- |
| 0 | aucun constat haut | inventaire affiché | résumé affiché | outil démarré |
| 1 | erreur d'exécution (journal de l'affaire verrouillé, sortie impossible à écrire) | journal de session impossible à écrire | le dossier n'a pas de `case.json` (le résumé est quand même affiché) | non installé, n'a pas pu démarrer, journal de session impossible à écrire |
| 2 | erreur d'utilisation (pas un dossier d'affaire, mauvais `--case`, identifiant de scellé inconnu, `--tool-exe` mal formé) | erreur d'utilisation | le dossier n'existe pas | outil inconnu, ou pas de `case.json` pour un outil d'analyse |
| 3 | au moins un constat haut | une signature sous une autre racine, ou invalide | — | refusé : non fiable sans `--yes-untrusted`, ou exécutable modifié |
| 130 | annulé (rapports partiels écrits) | | | |

### Messages

| Message | Cause et correction |
| --- | --- |
| `… is not a case folder (no case.json)` | Mauvais dossier, ou l'affaire n'a jamais été créée : créez-la avec rv-hashinv. |
| `the case folder … belongs to case X, not Y` | `--case` nomme une autre affaire. |
| `stale case lock … held by … for more than 10 minutes` | Un outil a planté pendant un ajout. Si aucun outil ne travaille sur l'affaire, supprimez `case-log.lock` à la main. |
| `the case log fails verification: a broken case is never extended` | Attendu avec `CASE_LOG_BROKEN` ; l'exécution est dans `--out`. |
| `the executable is not Rakvor-signed (unsigned): confirm to launch it anyway` | Version de développement ou non signée ; utilisez une version signée, ou `--yes-untrusted` en connaissance de cause. |
| `the executable changed since it was inventoried` | Le fichier a été remplacé après l'établissement de la liste : actualisez (*Actualiser*, ou relancez la commande). |
| `CROSSCHECK_UNAVAILABLE … is not installed on this workstation` | Installez l'outil, ou `--tool-exe`. Sous Linux aucun outil n'est « signé par Rakvor ». |
| `verify-log exited with N` | Le `verify-log` de cet outil n'a renvoyé ni 0 ni 3 (erreur d'utilisation, ancienne version) : contrôle croisé non fait. |
| Tous les outils *Signature invalide* sur un poste Rakvor | Peut-être la racine Rakvor n'est-elle pas accessible pour construire la chaîne sur cette machine ([installation.fr.md](installation.fr.md#4-contrôler-les-signatures-par-rapport-à-la-racine-rakvor)). |
