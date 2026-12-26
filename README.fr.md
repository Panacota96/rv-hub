> La version de référence est la version anglaise ([README.md](README.md)) ; cette traduction la suit.

<p align="center"><img src="assets/brand/rv-mark.png" width="96" alt="Logo RV de Rakvor"></p>

# RV Hub

[English](README.md) · [Español](README.es.md) · **Français**

<!-- forge:description -->
**Application principale des outils Rakvor.** Trouve les outils installés, contrôle leurs signatures, les lance sur un dossier d'affaire, montre l'affaire d'un coup d'œil et vérifie toute l'affaire.
<!-- /forge:description -->

[![CI](https://github.com/Panacota96/rv-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/Panacota96/rv-hub/actions/workflows/ci.yml)
![License](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-6B00FF)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6)

RV Hub est la fenêtre qu'un expert ouvre en premier. Les dix outils Rakvor restent des programmes séparés, signés
séparément ; le hub se place à côté d'eux et fait cinq choses :

1. Il **trouve** les outils installés (rv-triage, rv-hashinv, rv-pdfauth, rv-imgauth, rv-rsmf, rv-certcheck,
   rv-mailauth, rv-avauth, rv-timeline, rv-report), avec leur version et le SHA-256 de chaque exécutable.
2. Il **contrôle** la signature Authenticode de chaque outil, et que sa chaîne de certificats se termine à la racine
   Rakvor intégrée au hub (Windows).
3. Il **lance** l'application de bureau d'un outil sur un dossier d'affaire (`<tool>-gui.exe --case-dir CASE`), et
   enregistre quel exécutable a été démarré, sur quelle affaire, par qui. RV Triage, qui tourne sur la machine
   collectée, n'est jamais ouvert sur une affaire : il démarre sans argument.
4. Il **affiche** un tableau de bord de l'affaire en lecture seule : scellés, exécutions, constats par gravité, état
   des horodatages, et étapes suivantes suggérées (quel outil n'a pas encore examiné quel élément, et quand construire
   ou reconstruire la chronologie de l'affaire).
5. Il **vérifie toute l'affaire** (`rv-hub verify`) : le journal de l'affaire, le journal d'audit, le journal de revue
   et les horodatages de chaque exécution, les liens entre eux, et au besoin à nouveau chaque fichier de scellé ; puis
   il demande à l'outil propre de chaque exécution de vérifier aussi ses journaux (`<tool> verify-log`) et compare les
   deux réponses.

```mermaid
flowchart LR
    subgraph WS["Examiner workstation"]
        HUB["RV Hub<br/>tools · case · verify"]
        T1[["rv-hashinv"]]
        T2[["rv-pdfauth"]]
        T3[["rv-imgauth"]]
        T4[["rv-rsmf"]]
        T5[["rv-certcheck"]]
        T6[["rv-mailauth"]]
        T7[["rv-timeline"]]
    end
    CASE[("Case folder<br/>case.json · case-log.jsonl<br/>evidence/ · runs/")]
    SUSPECT[["rv-triage<br/>suspect machine, removable media"]]
    PKG[("Collected package<br/>hashed, audit-logged")]
    SUSPECT -- "collect" --> PKG
    PKG -. "registered by" .-> T1
    HUB -- "discover + signature check" --> T1 & T2 & T3 & T4 & T5 & T6 & T7
    HUB -- "launch --case-dir" --> T2
    T1 & T2 & T3 & T4 & T5 & T6 & T7 -- "each writes its own run" --> CASE
    HUB -. "reads (dashboard)" .-> CASE
    HUB -- "verify: writes only runs/rv-hub/ + 2 case-log entries" --> CASE
    HUB -- "cross-check: verify-log" --> T2
```

## Sommaire

- [Ce qu'il fait, et ce qu'il ne fait pas](#ce-quil-fait-et-ce-quil-ne-fait-pas)
- [Les dix outils et comment ils sont trouvés](#les-dix-outils-et-comment-ils-sont-trouvés)
- [Installer](#installer)
- [Démarrage rapide : application de bureau](#démarrage-rapide--application-de-bureau)
- [Démarrage rapide : ligne de commande](#démarrage-rapide--ligne-de-commande)
- [Sorties](#sorties)
- [Documentation](#documentation)
- [Organisation du projet](#organisation-du-projet)
- [Contribuer, sécurité, licence](#contribuer-sécurité-licence)
- [Licence](#licence)

## Ce qu'il fait, et ce qu'il ne fait pas

| Il fait | Il ne fait pas |
| --- | --- |
| Lister chaque outil Rakvor qu'il trouve, avec version, source, dossier et le SHA-256 de chaque exécutable | Installer, mettre à jour ou télécharger des outils (il signale seulement les nouvelles versions ; le programme d'installation Rakvor Suite est prévu, [rv-hub#2](https://github.com/Panacota96/rv-hub/issues/2)) |
| Contrôler la signature Authenticode de chaque exécutable et épingler sa chaîne à la racine Rakvor intégrée (Windows) | Contrôler les signatures sous Linux ou macOS : là l'état est *non vérifiée*, ce qui n'est pas une signature valide |
| Ne jamais lancer `describe` sur un exécutable signé sous une autre racine, non signé ou à la signature cassée ; ne lancer un tel outil qu'après votre confirmation, enregistrée d'abord | Rendre fiable une version non fiable : un lancement confirmé est enregistré comme non fiable |
| Ouvrir l'application de bureau d'un outil sur un dossier d'affaire | Analyser lui-même les scellés : l'analyse est le travail des outils |
| Montrer l'affaire en lecture seule, et suggérer les étapes suivantes avec leur raison | Créer une affaire : **seul l'outil d'enregistrement (rv-hashinv) écrit `case.json`** ; le bouton *Créer une affaire* du hub lance rv-hashinv |
| Vérifier le journal de l'affaire, chaque journal d'exécution, journal de revue, jeton d'horodatage et lien, et (avec `--rehash`) chaque fichier de scellé enregistré | **Modifier, déplacer ou supprimer les fichiers d'un autre outil** : une exécution cassée reste telle quelle, pour que l'expert l'explique |
| Demander à l'outil propre de chaque exécution son résultat de `verify-log` et signaler toute divergence (gravité haute) | Prouver que les constats d'un outil sont justes, ou que les scellés sont authentiques : la vérification montre l'intégrité, pas le contenu |
| Écrire sa vérification comme une exécution propre (`runs/rv-hub/<RUN-ID>/`), liée dans le journal de l'affaire | Écrire quoi que ce soit d'autre dans l'affaire : deux entrées du journal de l'affaire (`run_started`, `run_finished`) sont sa seule modification hors de son propre dossier d'exécution |

## Les dix outils et comment ils sont trouvés

| Outil | Rôle | Accepte (table intégrée) | Dépôt |
| --- | --- | --- | --- |
| **rv-triage** | collecte : tourne depuis un support amovible sur la machine Windows suspecte et collecte les données volatiles, les ruches du registre, les journaux d'événements, le prefetch, l'historique des navigateurs et les tâches planifiées dans un paquet haché et journalisé, que rv-hashinv enregistre ensuite au laboratoire | rien : ni dossier d'affaire ni fichier de scellé ; jamais suggéré, jamais ouvert sur une affaire | Panacota96/rv-triage |
| **rv-hashinv** | enregistrement : enregistre les scellés comme `E0001`, `E0002`, … ; crée l'affaire | tout fichier | [Panacota96/rv-hashinv](https://github.com/Panacota96/rv-hashinv) |
| **rv-pdfauth** | analyse : signaux d'authenticité de PDF | `.pdf`, ou contenu commençant par `%PDF-` | Panacota96/rv-pdfauth |
| **rv-imgauth** | analyse : authenticité d'images (JPEG, PNG, HEIC, WebP) | extensions d'image, ou octets magiques JPEG / PNG / WebP / HEIC / HEIF | [Panacota96/rv-imgauth](https://github.com/Panacota96/rv-imgauth) |
| **rv-rsmf** | conversion : exports de discussions en RSMF 2.0 | `.txt` (seulement s'il ressemble à un export de discussion), `.json`, `.html`, `.htm`, `.msg` (Teams), `.csv` | [Panacota96/rv-rsmf](https://github.com/Panacota96/rv-rsmf) |
| **rv-certcheck** | analyse : certificats, CRL, jetons d'horodatage, clés, CSR | `.crt .cer .der .pem .p7b .p7c .p12 .pfx .crl .tsr .tst .key .csr`, ou contenu DER / PEM | [Panacota96/rv-certcheck](https://github.com/Panacota96/rv-certcheck) |
| **rv-mailauth** | analyse : signaux d'authenticité de courriel (.eml, .msg Outlook, .mbox) | `.eml .mbox .msg`, ou un fichier composé (`.msg`) / une première ligne `From ` (mbox) | [Panacota96/rv-mailauth](https://github.com/Panacota96/rv-mailauth) |
| **rv-avauth** | analyse : signaux d'authenticité audio et vidéo (MP4/MOV/M4A/3GP, WAV/BWF/RF64, Ogg/Opus, MP3) | ces extensions, ou octets magiques ISO-BMFF `ftyp` / RIFF ou RF64 `WAVE` / `OggS` / `ID3` | [Panacota96/rv-avauth](https://github.com/Panacota96/rv-avauth) |
| **rv-timeline** | analyse : une chronologie de l'affaire à partir du journal de l'affaire et des exécutions de tous les autres outils (`build --case-dir`) | le dossier de l'affaire seulement (ses fichiers `.json`/`.jsonl`), jamais un fichier de scellé | [Panacota96/rv-timeline](https://github.com/Panacota96/rv-timeline) |
| **rv-report** | analyse : le rapport d'expertise assemblé à partir des exécutions vérifiées de l'affaire (`assemble --case-dir`) | le dossier de l'affaire seulement, jamais un fichier de scellé ; jamais suggéré pour un scellé, et ses exécutions ne comptent pas pour la suggestion de chronologie | [Panacota96/rv-report](https://github.com/Panacota96/rv-report) |

Un `.msg` Outlook est accepté à la fois par rv-mailauth et rv-rsmf : la vue de l'affaire lit sa classe de message et
suggère rv-mailauth pour un courriel (`IPM.Note…`), rv-rsmf pour un message Teams (`IPM.SkypeTeams.…`), et les deux
quand la classe ne peut pas être lue ([theory.md B10](docs/theory.md#b10-the-dashboard-and-the-suggestion-rules)).

rv-timeline lit le dossier de l'affaire, jamais un fichier de scellé. Il est suggéré dès que des exécutions terminées
de deux outils d'enregistrement ou d'analyse ou plus existent et qu'aucune exécution terminée de rv-timeline n'a
commencé après la fin de la plus récente (`timeline_not_built`, ou `timeline_outdated` avec les exécutions que la
chronologie ne couvre pas). Les propres exécutions de vérification de RV Hub ne comptent pas, et une affaire avec des
exécutions de moins de deux de ces outils ne reçoit pas de suggestion de chronologie.

**Nouvelles versions.** Au démarrage (et avec **Actualiser**), le hub consulte la page publique des versions de chaque
outil Rakvor sur github.com et indique sur chaque fiche si une version plus récente est publiée, avec sa page ;
`rv-hub tools --check-updates` fait de même en ligne de commande (JSON `updates`). Simple avertissement : rien n'est
téléchargé et le code de sortie ne change pas. Le réglage **Rechercher les nouvelles versions** (ou
`RV_NO_UPDATE_CHECK=1`) désactive la vérification pour tous les outils Rakvor du PC
([installation.fr.md](docs/installation.fr.md#vérification-des-versions)).

rv-triage (rôle `collection`) est listé avec la mention « collecte — s'exécute sur la machine suspecte ». Il n'est
jamais suggéré et ses exécutions ne comptent jamais pour la chronologie. Lancé depuis le hub, il s'ouvre sans argument,
jamais avec `--case-dir`, et l'entrée `tool_launched` du journal de session enregistre le dossier d'affaire non transmis
(`case_dir_not_passed`). Une affaire vide indique : « Collecté avec RV Triage ? Enregistrez le dossier de son paquet
avec RV HashInv. »

La découverte cherche à quatre endroits, dans cet ordre, et liste une seule fois un exécutable trouvé par plusieurs
sources, avec toutes ses sources ([theory.md B1](docs/theory.md#b1-discovery)) :

1. le registre de désinstallation de Windows, `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{AppId}_is1`,
   pour les AppId connus des programmes d'installation des outils ;
2. `%LOCALAPPDATA%\Programs\Rakvor\*\` (où chaque programme d'installation Rakvor place son outil) ;
3. les dossiers du `PATH` (les dix noms d'outils connus seulement) ;
4. les dossiers que vous ajoutez (par exemple des zips portables sur une clé USB), et leurs sous-dossiers directs.

Chaque outil signé par Rakvor est interrogé avec `describe --json` (schéma `rakvor.describe/1`, limite de 10 s) pour sa
version et ce qu'il accepte. Une version d'outil sans `describe` est décrite à partir de la table intégrée du hub et
affichée avec une version inconnue.

## Installer

**Windows 10/11** : depuis la page [Releases](https://github.com/Panacota96/rv-hub/releases) :

- `rv-hub-<version>-windows-x64-setup.exe` : programme d'installation par utilisateur, sans droits d'administrateur
  (groupe *Rakvor* dans le menu Démarrer, `rv-hub` facultatif dans le PATH), ou
- `rv-hub-<version>-windows-x64.zip` : portable ; décompressez et lancez.

Contrôlez d'abord le téléchargement (SHA256SUMS, provenance de la compilation, Authenticode par rapport à la racine
Rakvor), et attendez-vous à un avertissement SmartScreen pour la version signée en interne : voir
[docs/installation.fr.md](docs/installation.fr.md). Depuis les sources (Rust 1.88+) : `cargo build --release --locked`.

## Démarrage rapide : application de bureau

1. Lancez **RV Hub** depuis le menu Démarrer (*Rakvor → RV Hub*), ou `rv-hub-gui.exe`.
2. Onglet **Outils** : vérifiez que chaque outil dont vous avez besoin a un badge vert *Signé Rakvor*. Ajoutez un
   dossier portable si un outil est sur une clé USB.
3. Onglet **Affaire** : *Ouvrir* un dossier d'affaire (le dossier avec `case.json`), ou *Créer une affaire*, qui lance
   rv-hashinv sur un dossier vide. Lisez le tableau des scellés, les exécutions et les *Étapes suivantes suggérées* ;
   un clic ouvre l'outil suggéré sur l'affaire.
4. Onglet **Vérifier** : cochez *recalculer l'empreinte des scellés enregistrés* si vous voulez relire les scellés,
   puis *Lancer la vérification*. *Ouvrir le rapport* ouvre le résultat.

Fenêtre par fenêtre : [docs/usage-gui.fr.md](docs/usage-gui.fr.md).

## Démarrage rapide : ligne de commande

```powershell
rv-hub self-test                                    # every hash algorithm against published test vectors

rv-hub tools                                        # inventory: tool, version, source, signature, folder
rv-hub tools --add-folder E:\rakvor-portable --check-signatures

rv-hub case --case-dir D:\cases\CASE-2026-014       # read-only summary and suggested next steps
rv-hub launch rv-pdfauth --case-dir D:\cases\CASE-2026-014

# Verify the whole case: logs, links, timestamps, cross-check with each run's own tool. The hub's own run is
# timestamped by an online TSA by default (only its chain head is sent); --no-timestamp for offline labs.
rv-hub verify --case-dir D:\cases\CASE-2026-014 --actor "Ana Ruiz"

# ...validating the TSA certificate chain of every token against your CA bundle
rv-hub verify --case-dir D:\cases\CASE-2026-014 --tsa-ca C:\certs\tsa-roots.pem

# ...and read every registered evidence file again (copies moved to F:\copies)
rv-hub verify --case-dir D:\cases\CASE-2026-014 --rehash --evidence-dir F:\copies --lang es
```

| Code de sortie | `verify` | `tools` | `launch` |
| :-: | --- | --- | --- |
| 0 | aucun constat de gravité haute : l'affaire se vérifie | inventaire affiché | outil démarré |
| 1 | erreur d'exécution (journal de l'affaire verrouillé, sortie impossible à écrire) | journal de session impossible à écrire | non installé, ou n'a pas pu démarrer |
| 2 | erreur d'utilisation (pas un dossier d'affaire, identifiant de scellé inconnu, …) | erreur d'utilisation | outil inconnu, ou pas de `case.json` pour un outil d'analyse |
| 3 | au moins un constat de gravité haute | un exécutable signé sous une autre racine, ou avec une signature invalide | refusé : non signé par Rakvor (sans `--yes-untrusted`), ou l'exécutable a changé |
| 130 | annulé (rapports partiels écrits) | | |

Les six tâches courantes, pas à pas, et chaque bouton de l'application de bureau :
[docs/quick-guide.fr.md](docs/quick-guide.fr.md). Chaque commande, option et code de sortie :
[docs/usage-cli.md](docs/usage-cli.md) (généré depuis `--help`, en anglais). Le déroulé complet :
[docs/usage.fr.md](docs/usage.fr.md). Une vraie affaire d'exemple : [examples/](examples/README.md).

## Sorties

```mermaid
flowchart TB
    subgraph CASE["&lt;CASE&gt;/ (written by the tools)"]
        CL["case-log.jsonl<br/>+ run_started / run_finished of the hub"]
        RUNS["runs/&lt;tool&gt;/&lt;RUN-ID&gt;/ (read only)"]
        HUBRUN["runs/rv-hub/&lt;RUN-ID&gt;/"]
    end
    HUBRUN --> LOGS["logs/<br/>audit.jsonl · audit.log · hashes.csv<br/>environment.json · timestamp-N.tsr|.json"]
    HUBRUN --> REP["reports/<br/>statistics.json|.LANG.html|.LANG.pdf"]
    REP --> IT["items/NNNNN-…/ one per case log, run, evidence file<br/>technical · summary · custody (.json/.html/.pdf)"]
    DATA[("%LOCALAPPDATA%\Rakvor\RV Hub<br/>settings.json · logs/&lt;SESSION-ID&gt;/audit.jsonl")]
```

- **Exécution de vérification :** `<CASE>\runs\rv-hub\<RUN-ID>\`, liée dans le journal de l'affaire. Quand le journal
  de l'affaire lui-même est cassé, il n'est jamais prolongé, et l'exécution va à la place dans `--out` (par défaut
  `.\rakvor-out`).
- **Journal de session du hub :** chaque inventaire, lancement, confirmation et action de la fenêtre, chaînés par
  empreinte, dans `%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\` (à changer avec `RV_HUB_DATA_DIR`).
- Chaque code de constat, sa gravité, ce qu'il montre et ce qu'il ne prouve pas : [docs/reports.md](docs/reports.md).

## Documentation

| Page | Pour |
| --- | --- |
| [docs/quick-guide.fr.md](docs/quick-guide.fr.md) | Les six tâches courantes (outils, résumé de l'affaire, lancement, verify, verify-log et verify-case, timestamp), chaque bouton de la GUI, codes de sortie |
| [docs/usage.fr.md](docs/usage.fr.md) | Déroulé complet : outils, affaire, lancement, vérification, lire le résultat, dépannage |
| [docs/usage-gui.fr.md](docs/usage-gui.fr.md) | L'application de bureau, onglet par onglet |
| [docs/usage-cli.md](docs/usage-cli.md) | Chaque commande et option (généré depuis `--help`, en anglais) |
| [docs/theory.md](docs/theory.md) | Comment il fonctionne : partie en langage simple pour les clients et les tribunaux, partie experte pour les experts et les experts de la partie adverse (en anglais) |
| [docs/admissibility.md](docs/admissibility.md) | Exigences de Colombie, France/UE, ISO/IEC, SWGDE et États-Unis/Royaume-Uni rapportées au hub ; limites et lacunes (projet en attente de revue juridique, en anglais) |
| [docs/reports.md](docs/reports.md) | Types de rapports, chaque code de constat avec sa gravité, ce qu'il montre et ce qu'il ne prouve pas (en anglais) |
| [docs/contracts.md](docs/contracts.md) | Les formats communs à tous les outils Rakvor : qui écrit chaque fichier, qui le lit et les règles pour les deux (en anglais) |
| [docs/case-folder.md](docs/case-folder.md) | Ce que le hub lit dans un dossier d'affaire et les seules choses qu'il écrit (en anglais) |
| [docs/forensic-audit.md](docs/forensic-audit.md) | La piste d'audit du hub : journal de session, exécution de vérification, chaîne d'empreintes, correspondance ISO/IEC 27037 (en anglais) |
| [docs/architecture.md](docs/architecture.md) | Moteur, CLI et GUI ; découverte, signature, lancement et vérification en diagrammes de séquence (en anglais) |
| [docs/installation.fr.md](docs/installation.fr.md) | Installer et vérifier le hub, SmartScreen, signatures par rapport à la racine Rakvor, emplacement des fichiers, le programme d'installation Suite prévu |
| [docs/development.md](docs/development.md) | Compiler, tester, CI/CD et publier (en anglais) |
| [docs/adr/0001-language.md](docs/adr/0001-language.md) | Pourquoi Rust |

Le README, le guide rapide, le guide d'utilisation, le guide de l'application de bureau et le guide d'installation
existent aussi en espagnol (`.es.md`) et en français (`.fr.md`) ; les pages en anglais font référence.

## Organisation du projet

```text
rv-hub/
├── src/
│   ├── core/      rv_hub_core: tools, signature, launch, session, case_view, suggest, checks, run (never prints)
│   ├── cli/       rv-hub command line (clap)
│   └── gui/       rv-hub-gui desktop app (egui); src/state/ holds every testable rule
├── i18n/          wording of findings, limitations, suggestions and the window: en.json, es.json, fr.json
├── schemas/       JSON Schemas: describe, hub-tools, hub-case, statistics and per-item reports
├── packaging/     Windows installer (Inno Setup) and the Rakvor code-signing root (signing/)
├── docs/          documentation (Mermaid diagrams render on GitHub)
├── scripts/       docs checks (translations keep the shape of the English pages)
├── tests/         independent Python verifier, tampered-case generator, golden case
├── examples/      a real case folder made by the tools, expected findings and hashes
└── .github/       CI and release workflows
```

## Contribuer, sécurité, licence

- Comment contribuer : [CONTRIBUTING.md](CONTRIBUTING.md) · Modifications : [CHANGELOG.md](CHANGELOG.md)
- Signaler une vulnérabilité en privé : [SECURITY.md](SECURITY.md)
- Licence : voir [Licence](#licence). Mentions des tiers : [NOTICE](NOTICE).

## Licence

Code source disponible, usage non commercial : [PolyForm Noncommercial 1.0.0](LICENSE). Toute personne peut
utiliser, étudier, modifier et partager RV Hub à des fins non commerciales. La mention est obligatoire dans tout
usage : « RV Hub by Rakvor », en conservant la ligne `Required Notice:` de [LICENSE](LICENSE). L'usage commercial
(le vendre, des services payants, l'usage dans le travail rémunéré d'une entreprise à but lucratif) nécessite une
licence écrite de Rakvor : voir [COMMERCIAL.md](COMMERCIAL.md). Rakvor conserve tous les droits commerciaux en tant
que titulaire du droit d'auteur. Les textes de licence de Rakvor ([COMMERCIAL.md](COMMERCIAL.md), [NOTICE](NOTICE),
cette section) sont des projets, à faire vérifier par un avocat (*to be verified* ; Colombie, France), et ne
constituent pas un avis juridique. Les composants tiers conservent leurs propres licences : [NOTICE](NOTICE).
