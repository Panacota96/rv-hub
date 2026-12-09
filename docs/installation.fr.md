> La version de référence est la version anglaise ([installation.md](installation.md)) ; cette traduction la suit.

# Installation et vérification (Windows 10/11)

RV Hub s'exécute **localement** sur le poste Windows 10 ou 11 (x64) de l'expert. Il ne demande ni droits
d'administrateur ni environnement d'exécution (runtime C statique). Son accès réseau se limite à l'horodatage RFC 3161
facultatif d'une exécution de vérification et à la vérification facultative des versions. Cette page couvre : obtenir
une version, **prouver qu'il s'agit de la compilation authentique**, l'avertissement SmartScreen, le contrôle des
signatures par rapport à la racine Rakvor, l'installation (zip portable ou programme d'installation par utilisateur),
le self-test au premier lancement, l'emplacement du journal de session et des réglages du hub, les outils eux-mêmes,
le programme d'installation Rakvor Suite prévu, la compilation à partir des sources et la désinstallation.

Pourquoi la vérification compte : un tribunal peut demander comment vous savez que le programme exécuté est celui dont
un expert a examiné le code. Les étapes 2–4 et 6 apportent cette réponse ; gardez leur sortie au dossier
([admissibility.md](admissibility.md#examiner-checklist-before-relying-on-a-verification), étape 1, en anglais).

```mermaid
flowchart TB
    A["1 · Download<br/>setup.exe or zip + SHA256SUMS"] --> B["2 · SHA-256 of each file<br/>= SHA256SUMS?"]
    B -->|no| X["Stop: do not use<br/>re-download, report"]
    B -->|yes| C["3 · Provenance<br/>gh attestation verify"]
    C -->|fails| X
    C -->|ok| D["4 · Authenticode<br/>chain ends at the Rakvor root?"]
    D -->|no / NotSigned| X2["Not a Rakvor-signed build:<br/>do not use for casework"]
    D -->|yes| E{"5 · Install"}
    E -->|portable| F["Unblock + extract"]
    E -->|installer| G["Per-user setup.exe<br/>(SmartScreen: see 5c)"]
    F --> H["6 · self-test + sample case<br/>exit 0, hashes match"]
    G --> H
    H --> T["7 · rv-hub tools --check-signatures<br/>every tool TOOL_SIGNED_RAKVOR"]
    T --> J["Ready for casework"]
```

## Prérequis

| Élément | Prérequis |
| --- | --- |
| Système d'exploitation | Windows 10 ou 11, x64 (`MinVersion=10.0`, `ArchitecturesAllowed=x64compatible`). Linux : compiler à partir des sources ; le contrôle de signature est alors *not checked* ([theory.md B2](theory.md#b2-the-signature-check)). |
| Droits | Utilisateur standard. Le programme d'installation est par utilisateur (`PrivilegesRequired=lowest`). |
| Disque | Les deux exécutables et la documentation (quelques Mo). Une exécution de vérification écrit environ 11 fichiers de rapport par élément pour une langue. |
| Graphisme | Aucun prérequis : la GUI fonctionne aussi sur des machines virtuelles sans pilote GPU (rendu logiciel). |
| Réseau | Aucun, sauf la demande facultative d'horodatage de `verify` (voir l'[étape 8](#8-usage-hors-ligne-et-sur-poste-isolé)) et les vérifications facultatives des versions (ligne suivante, et `rv-hub tools --check-updates`). |
| Vérification des versions | Facultative, simple avertissement : l'application de bureau au démarrage et `rv-hub update-check` lisent la page publique de la dernière version sur github.com ([Vérification des versions](#vérification-des-versions)) ; `RV_NO_UPDATE_CHECK=1` la désactive. |
| Les outils Rakvor | Installés séparément (leurs propres programmes d'installation ou zips portables), ou plus tard par le programme d'installation Rakvor Suite ([étape 10](#10-le-programme-dinstallation-rakvor-suite-prévu)). Le hub fonctionne sans eux ; il n'a alors rien à lancer et le contrôle croisé n'est pas disponible. |

## 1. Téléchargement

Depuis la page GitHub Releases de `Panacota96/rv-hub` :

| Fichier | Ce que c'est |
| --- | --- |
| `rv-hub-X.Y.Z-windows-x64-setup.exe` | Programme d'installation Inno Setup, par utilisateur |
| `rv-hub-X.Y.Z-windows-x64.zip` | Portable : `rv-hub.exe`, `rv-hub-gui.exe`, README, LICENSE, COMMERCIAL.md, NOTICE, CHANGELOG, `docs/`, `examples/` |
| `SHA256SUMS` | SHA-256 du zip, du programme d'installation et du SBOM (format `sha256sum`) |
| `sbom.cdx.json` | Nomenclature logicielle CycloneDX |

Mettez-les dans un dossier, par ex. `C:\Rakvor\downloads\rv-hub-0.1.0\`.

## 2. Vérifier le téléchargement

```powershell
cd C:\Rakvor\downloads\rv-hub-0.1.0
Get-Content .\SHA256SUMS | ForEach-Object {
    $hash, $name = $_ -split '\s+', 2
    $name = $name.TrimStart('*').Replace('./', '')
    if (Test-Path $name) {
        $actual = (Get-FileHash -Algorithm SHA256 $name).Hash.ToLower()
        if ($actual -eq $hash) { "OK    $name" } else { "FAIL  $name  (got $actual)" }
    } else { "skip  $name (not downloaded)" }
}
```

Chaque fichier téléchargé doit afficher `OK`. `SHA256SUMS` vient du même flux et n'est pas lui-même attesté ; l'étape 3
est le contrôle le plus fort.

## 3. Vérifier la provenance de la compilation

Chaque zip et programme d'installation porte une attestation de provenance GitHub : une déclaration signée selon
laquelle ce fichier exact a été compilé par le flux de publication du dépôt à partir d'un commit donné.

```powershell
gh attestation verify .\rv-hub-0.1.0-windows-x64.zip --repo Panacota96/rv-hub
gh attestation verify .\rv-hub-0.1.0-windows-x64-setup.exe --repo Panacota96/rv-hub
```

Notez le flux et le commit qu'elle nomme. Pour un laboratoire isolé, vérifiez sur une machine connectée et transportez
les fichiers vérifiés sur un support protégé en écriture.

## 4. Contrôler les signatures par rapport à la racine Rakvor

Rakvor signe ses versions avec un **certificat interne de signature de code** dont l'AC racine est
`packaging/signing/rakvor-code-signing-root.cer` (dans l'arborescence des sources et installée sur les machines de
Rakvor). Le flux de publication signe `rv-hub.exe`, `rv-hub-gui.exe` et le programme d'installation seulement quand le
secret de signature est configuré (`SIGN_PFX_BASE64` ; SHA-256 avec un horodatage RFC 3161), puis prouve sur
l'exécuteur que les signatures remontent à cette racine (`signtool verify /pa`). La signature ne porte que le
certificat de signature (la feuille) : le flux nomme la racine avec `signtool sign /ac`, mais signtool laisse une racine
auto-signée hors du bloc de signature. Sur une machine où la racine Rakvor est installée, Windows construit la chaîne
depuis son magasin. Sur une machine sans elle, Windows ne peut pas construire la chaîne (`CERT_E_CHAINING`) ; RV Hub la
reconstruit alors lui-même avec la racine qu'il épingle comme seule racine de confiance (même feuille, l'heure de
signature, usage de signature de code exigé), si bien qu'une version Rakvor reste `SignedRakvor` pour le hub alors que
Windows la dit non fiable. La révocation n'est pas contrôlée ([theory.md B2](theory.md#b2-the-signature-check)).

L'empreinte SHA-256 de la racine, la valeur que le hub embarque et avec laquelle il compare :

```text
dc9ba1a2fcd4f0633c5214b7cceb25bed8f3f7d9ebaf111590250cbcaa83df60
```

Contrôlez un exécutable (le programme d'installation avant de le lancer ; `rv-hub.exe` et `rv-hub-gui.exe` après
extraction ou installation) avec PowerShell. Cela construit la chaîne comme Windows et affiche le SHA-256 de sa racine :

```powershell
function Test-RakvorSignature($path) {
    $sig = Get-AuthenticodeSignature $path
    if ($sig.Status -eq 'NotSigned') { return "$path : NOT SIGNED" }
    $chain = New-Object Security.Cryptography.X509Certificates.X509Chain
    $chain.ChainPolicy.RevocationMode = 'NoCheck'
    [void]$chain.Build($sig.SignerCertificate)
    $root = $chain.ChainElements[$chain.ChainElements.Count - 1].Certificate
    $sha = [BitConverter]::ToString(
        [Security.Cryptography.SHA256]::Create().ComputeHash($root.RawData)).Replace('-', '').ToLower()
    "$path : $($sig.Status) ; root $($root.Subject) ; SHA-256 $sha"
}
Test-RakvorSignature .\rv-hub-0.1.0-windows-x64-setup.exe
```

| Résultat | Signification |
| --- | --- |
| `Valid` et SHA-256 de la racine `dc9ba1a2…df60` | Signé par Rakvor et intact |
| `UnknownError` / « not trusted » et SHA-256 de la racine `dc9ba1a2…df60` | Signé par Rakvor et intact, mais la racine Rakvor n'est pas installée dans ce Windows : installez-la (ci-dessous) ou acceptez que SmartScreen et Windows le disent non fiable. Le hub l'accepte : il épingle la racine, il n'utilise pas le magasin de Windows |
| SHA-256 de la racine différent | **Pas** une compilation Rakvor : ne l'utilisez pas |
| `HashMismatch` | Modifié après la signature : ne l'utilisez pas |
| `NotSigned` | Compilé sans le secret de signature : pas pour des affaires |

Pour **Windows** (et le contrôle PowerShell ci-dessus), la chaîne ne peut se terminer à la racine Rakvor que si cette
racine est installée dans les *Autorités de certification racines de confiance* de l'utilisateur ou de la machine : la
signature ne la porte pas. Sans elle, `Get-AuthenticodeSignature` indique `UnknownError` et le contrôle ci-dessus ne
peut pas montrer la racine ; contrôlez avec le fichier de la racine (`X509Chain` avec `CustomRootTrust`, comme le fait la
vérification de publication) ou installez la racine. RV Hub n'a pas besoin qu'elle soit installée (il épingle la racine
et construit la chaîne lui-même). Pour l'installer pour l'utilisateur courant seulement :

```powershell
Import-Certificate -FilePath .\rakvor-code-signing-root.cer -CertStoreLocation Cert:\CurrentUser\Root
```

Windows demande une confirmation et montre l'empreinte SHA-1 du certificat ; comparez le SHA-256 du certificat
(`(Get-FileHash .\rakvor-code-signing-root.cer).Hash`, qui est le SHA-256 de ses octets DER) avec la valeur ci-dessus
avant d'accepter.

Après l'installation, le hub fait le même contrôle pour chaque outil qu'il trouve :
`rv-hub tools --check-signatures` (étape 7).

## 5. Installer

### 5a. Zip portable

```powershell
Unblock-File .\rv-hub-0.1.0-windows-x64.zip
Expand-Archive .\rv-hub-0.1.0-windows-x64.zip -DestinationPath C:\Rakvor\tools\rv-hub-0.1.0
C:\Rakvor\tools\rv-hub-0.1.0\rv-hub.exe --version
```

Gardez un dossier par version, pour pouvoir relancer une vérification passée avec la version exacte enregistrée dans
son `environment.json`.

### 5b. Programme d'installation (par utilisateur, sans administrateur)

Lancez `rv-hub-X.Y.Z-windows-x64-setup.exe` (assistant en anglais, espagnol ou français). Il installe dans
`%LOCALAPPDATA%\Programs\Rakvor\RV Hub\`, crée un groupe **Rakvor** dans le menu Démarrer (*RV Hub* et *RV Hub
documentation*) et propose deux tâches : **Add the rv-hub command to PATH** (PATH de l'utilisateur, cochée à la première
installation) et une icône sur le bureau. Son AppId est `{703D49A5-7B83-4C62-A97F-ED13C341CC23}`, distinct de celui de
chaque outil. Ouvrez ensuite un nouveau terminal pour que le PATH s'applique.

Sans intervention :

```powershell
.\rv-hub-0.1.0-windows-x64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS="addtopath"
```

Le programme d'installation copie les exécutables, README, LICENSE, COMMERCIAL.md, NOTICE, CHANGELOG, `docs\` et les
scellés d'exemple ; le dossier de l'affaire d'exemple et les scripts sont dans le zip et dans l'arborescence des
sources.

### 5c. SmartScreen

Windows SmartScreen juge un téléchargement sur la **réputation** du certificat de son éditeur. Le certificat de
signature de code de Rakvor est privé, il n'a donc pas de réputation publique, et SmartScreen affiche *« Windows a
protégé votre ordinateur »* pour le programme d'installation et le premier lancement des exécutables, même correctement
signés.

Seulement après réussite des étapes 2–4 : *Informations complémentaires → Exécuter quand même*. L'avertissement ne dit
rien de l'intégrité du fichier ; SHA256SUMS, la provenance et la racine Rakvor le disent. Installer la racine Rakvor
(étape 4) fait afficher l'éditeur par Windows, mais ne donne pas à lui seul de réputation auprès de SmartScreen.

## 6. Autotest du premier lancement et exemple

```powershell
rv-hub --version
rv-hub self-test
```

`self-test` affiche `PASS` pour md5, sha1, sha256, sha512, sha3-256 et blake3 (réponses connues pour `"abc"`), code de
sortie 0.

Vérifiez ensuite l'affaire d'exemple (un vrai dossier d'affaire produit par les outils, voir
[examples/](../examples/README.md)) depuis le zip portable :

```powershell
$env:RV_NO_TIMESTAMP = "1"           # optional: no TSA request
.\examples\sample\run.ps1 -Bin .\rv-hub.exe
```

Attendu : l'autotest, puis `DONE`, **10 éléments** (le journal de l'affaire, quatre exécutions, cinq fichiers de
scellés), **constats high 0, medium 0, low 0, info 4**, codes `RUN_LOG_INTACT`, `case: SAMPLE-1 … runs 4 (intact 4 …) |
evidence re-hashed 5 (match 5 …)`, puis `OK … chain intact` de `verify-log`, et
`hashes.csv matches expected_hashes.csv (5 files: size, SHA-256, MD5)` ; code de sortie 0. Le script travaille sur une
copie dans `examples\sample\out\` ; l'affaire versionnée ne change jamais. Il tourne avec `--crosscheck off`, donc le
contrôle croisé ne fait pas partie de ce contrôle.

Gardez la sortie de la console comme trace de cette vérification.

## 7. Les outils Rakvor

Installez chaque outil depuis sa propre version publiée, contrôlée de la même façon (étapes 2–4). Le programme
d'installation de chaque outil le place dans `%LOCALAPPDATA%\Programs\Rakvor\<Titre de l'outil>\`, où le hub le
trouve ; une copie portable est trouvée une fois son dossier ajouté (*Outils → Dossiers portables*, ou `--add-folder`).
Puis :

```powershell
rv-hub tools --check-signatures
```

Chaque exécutable que vous utiliserez doit afficher `TOOL_SIGNED_RAKVOR`. `tools` sort avec 3 quand un exécutable est
signé sous une autre racine ou a une signature invalide. Gardez l'inventaire avec l'affaire :
`rv-hub tools --json > tools.json`.

**rv-imgauth 0.2.0 et rv-pdfauth partagent un AppId d'installation** (`{B2454915-…}`), hérité par erreur. Installer
l'un peut mettre à jour ou désinstaller l'autre. Si vous avez installé RV ImgAuth 0.2.0 après RV PDFAuth,
**réinstallez RV PDFAuth** ; le hub affiche cet avertissement pour un outil trouvé sous cette clé. rv-imgauth utilise
son propre AppId depuis la 0.2.1.

## 8. Usage hors ligne et sur poste isolé

Le hub n'a ni télémétrie ni contrôle de licence, et ne télécharge pas d'outils. Outre les vérifications facultatives
des versions ([Vérification des versions](#vérification-des-versions), et `rv-hub tools --check-updates`), son seul
accès sortant est la requête RFC 3161 de `rv-hub verify` (un HTTP POST d'une empreinte de 32 octets, par défaut
`http://timestamp.digicert.com`).

| Pour désactiver l'horodatage | Comment |
| --- | --- |
| Une vérification | `--no-timestamp` |
| Chaque exécution de la CLI dans la session ou sur le PC | `$env:RV_NO_TIMESTAMP = "1"` (ou une variable d'environnement de l'utilisateur) |
| GUI | décochez *Horodatage qualifié* dans l'onglet Vérifier |

Avec l'horodatage activé mais sans réseau, l'exécution se termine avec `timestamp_pending` ; plus tard
`rv-hub timestamp <log folder>` l'ajoute. `--tsa-url` choisit une TSA interne ou qualifiée. Malgré le libellé de
l'application, cet horodatage n'est qualifié au sens d'eIDAS que si l'adresse de la TSA est celle d'un prestataire de
services de confiance qualifié (QTSP) inscrit sur une liste de confiance de l'UE ; l'adresse par défaut (DigiCert) ne
l'est pas (*to be verified* : à vérifier avec un avocat). Lancer des outils, `describe` et `verify-log` sont des
démarrages de processus locaux, pas des accès réseau.

## 9. Emplacement des fichiers

| Quoi | Emplacement |
| --- | --- |
| Programme (installation) | `%LOCALAPPDATA%\Programs\Rakvor\RV Hub\` (`rv-hub.exe`, `rv-hub-gui.exe`, `docs\`, `examples\sample\evidence\`, `unins000.exe`) |
| Programme (portable) | le dossier que vous avez extrait |
| **Dossier de données du hub** | `%LOCALAPPDATA%\Rakvor\RV Hub\` (à changer avec `RV_HUB_DATA_DIR` ; Linux : `$XDG_DATA_HOME/rakvor/rv-hub` ou `~/.local/share/rakvor/rv-hub`) |
| **Journal de session** | `<hub data>\logs\<SESSION-ID>\audit.jsonl`, `audit.log`, `environment.json` : un journal chaîné par empreinte par processus du hub (inventaires, lancements, confirmations, actions de la fenêtre). Contrôlez-le avec `rv-hub verify-log <ce dossier>` |
| **Réglages** (GUI) | `<hub data>\settings.json` (`rakvor.hub-settings/1` : dossiers portables ajoutés, affaires récentes, langue de l'interface). Si le dossier de données ne peut pas être écrit, `%TEMP%\rakvor-rv-hub\` est utilisé et la fenêtre le dit ; si aucun ne peut l'être, les réglages ne durent que la session |
| Exécutions de vérification | `<CASE>\runs\rv-hub\<RUN-ID>\` ; quand le journal de l'affaire est cassé, `--out` (par défaut `.\rakvor-out`, relatif au dossier courant) : `logs\<RUN-ID>\`, `reports\<RUN-ID>\` |
| Certificat de signature | là où vous le gardez ; seuls son chemin, son sujet et son empreinte SHA-256 sont journalisés, jamais le mot de passe |

La CLI écrit un journal de session pour `tools` et `launch` ; `case`, `describe` et `verify` non (une vérification écrit
son propre journal d'exécution dans l'affaire). La GUI ouvre un journal de session par fenêtre ; quand elle ne peut pas
le créer, la fenêtre le dit et chaque lancement est refusé, car un lancement doit être enregistré.

## 10. Le programme d'installation Rakvor Suite prévu

Pas encore disponible : suivi dans [rv-hub#2](https://github.com/Panacota96/rv-hub/issues/2). Le plan est un seul
`rakvor-suite-<version>-setup.exe` qui installe RV Hub et les outils :

```mermaid
flowchart LR
    C["suite/components.toml<br/>tool → version + zip SHA-256"] --> D["release job 'suite'<br/>download the tool zips<br/>(RAKVOR_SUITE_TOKEN)"]
    D --> K{"SHA256SUMS match?<br/>every exe chains to<br/>the Rakvor root?"}
    K -- no --> F["Fail closed:<br/>no suite, hub installer only"]
    K -- yes --> B["Bundle hub + tools<br/>Inno Setup"]
    B --> S["Sign the suite installer"]
```

- `suite/components.toml` fixe la version de chaque outil et le SHA-256 de son zip publié ;
- le travail de publication télécharge ces zips, contrôle `SHA256SUMS` et la signature de chaque exécutable par rapport
  à la racine Rakvor, assemble et signe le programme d'installation de la suite, en échouant au moindre écart ;
- il **demande le secret de dépôt `RAKVOR_SUITE_TOKEN`** : un jeton à granularité fine avec accès en lecture aux dépôts
  des outils. Sans lui le travail est ignoré et seul le programme d'installation du hub est publié.

Ni `suite/` ni le travail `suite` n'existent dans cette version.

## 11. Compiler à partir des sources pour les auditeurs

| Élément | Version |
| --- | --- |
| Rust | fixée par [rust-toolchain.toml](../rust-toolchain.toml) : **1.97.0** (rustup la choisit dans l'arborescence des sources) ; minimum `rust-version = "1.88"` |
| Éditeur de liens Windows | Visual Studio 2022 Build Tools (MSVC + Windows SDK) ; CRT statique fixé dans `.cargo/config.toml` |
| Facultatif | Python 3 (bibliothèque standard) pour `tests/verify_chain.py` ; `pyhanko` pour les tests de signature PDF |

```powershell
git clone https://github.com/Panacota96/rv-hub.git
cd rv-hub
git checkout v0.1.0                              # the tag under review
cargo build --release --locked -p rv-hub-cli -p rv-hub-gui
.\target\release\rv-hub.exe self-test
.\examples\sample\run.ps1 -Bin .\target\release\rv-hub.exe
cargo test --workspace --locked
```

```bash
# Linux (CLI; the signature check reports "not checked")
cargo build --release --locked -p rv-hub-cli
examples/sample/run.sh target/release/rv-hub
```

`--locked` refuse de compiler si `Cargo.lock` devait changer, donc l'ensemble des dépendances est égal à
`environment.json` → `dependencies` et au SBOM. Les exécutables ne sont pas garantis identiques bit à bit à ceux publiés
(données du moment de l'édition des liens) ; l'attestation de provenance lie le binaire publié au commit, et
l'exécution de l'exemple montre l'équivalence fonctionnelle.

## 12. Désinstaller

- **Programme d'installation :** *Paramètres → Applications → Applications installées → RV Hub → Désinstaller*, ou
  `unins000.exe` dans le dossier du programme. L'entrée PATH de l'utilisateur n'est pas retirée dans cette version :

  ```powershell
  $dir = "$env:LOCALAPPDATA\Programs\Rakvor\RV Hub"
  $p = [Environment]::GetEnvironmentVariable("Path", "User").Split(";") | Where-Object { $_ -and $_ -ne $dir }
  [Environment]::SetEnvironmentVariable("Path", ($p -join ";"), "User")
  ```

- **Portable :** supprimez le dossier.
- **Conservés volontairement :** le dossier de données du hub (`%LOCALAPPDATA%\Rakvor\RV Hub\` : journaux de session et
  réglages) et chaque dossier d'affaire. Les journaux de session font partie de la trace des versions d'outils lancées
  sur chaque affaire ; archivez-les avec les affaires avant de les supprimer.

## 13. Problèmes d'installation

| Symptôme | Cause et correction |
| --- | --- |
| SmartScreen « Windows a protégé votre ordinateur » | Certificat privé, sans réputation ([5c](#5c-smartscreen)). Après les étapes 2–4 : *Informations complémentaires → Exécuter quand même*. |
| Tous les outils affichent *Signature invalide* alors que ce sont des versions Rakvor | RV Hub avant la 0.6.1 exigeait la racine Rakvor installée dans Windows (les signatures ne portent que la feuille) : mettez à jour RV Hub, ou installez la racine (étape 4) et actualisez. *Signé par une autre racine* avec une autre empreinte signifie que ce n'est pas une compilation Rakvor. |
| Tous les outils affichent *Signature non contrôlée* | Pas Windows. Les signatures ne sont contrôlées que sous Windows. |
| Un outil manque dans la liste | Absent du registre, de `%LOCALAPPDATA%\Programs\Rakvor\*\`, du `PATH` (noms connus seulement) et des dossiers ajoutés : ajoutez son dossier. |
| Un outil affiche une version inconnue, « +builtin » | Cette version n'a pas de `describe`, ou il n'a pas été lancé (non signé par Rakvor). La table intégrée est utilisée. |
| RV PDFAuth a disparu après l'installation de RV ImgAuth | AppId partagé de rv-imgauth 0.2.0 : réinstallez RV PDFAuth ([étape 7](#7-les-outils-rakvor)). |
| La fenêtre dit qu'aucun journal de session n'a pu être créé, et les lancements sont refusés | Aucun journal de session n'a pu être créé (dossier de données et dossier temporaire non accessibles en écriture). Corrigez les droits ou fixez `RV_HUB_DATA_DIR`. |
| `self-test` affiche `FAIL` | N'utilisez pas cette compilation ; retéléchargez et refaites les étapes 2–4. |

## Vérification des versions

Une version plus récente est-elle publiée ? L'outil peut vous le dire ; il ne se met jamais à jour tout seul.

| | |
| --- | --- |
| Quand | L'application de bureau vérifie une fois au démarrage, en arrière-plan (un bandeau avec la page de la version n'apparaît que lorsqu'une version plus récente existe). La CLI ne vérifie qu'avec `rv-hub update-check` (`--json` pour les scripts ; sortie 0 = dernière, 3 = version plus récente, 1 = vérification impossible). Aucune autre commande ne contacte le réseau pour cela. RV Hub vérifie chaque outil qu'il liste. |
| Ce qui est envoyé | Un HTTPS GET de `https://github.com/Panacota96/rv-hub/releases/latest` (la redirection est lue, pas suivie) avec `User-Agent: rv-hub/<version>` et aucun autre en-tête, cookie ni paramètre : rien sur l'affaire, les scellés, l'expert ou la machine. |
| Ce qu'elle fait | Elle nomme la version plus récente et sa page. Elle ne télécharge ni n'installe jamais rien : téléchargez la version et vérifiez-la (`SHA256SUMS`, chaîne Authenticode jusqu'à la racine Rakvor) comme dans [Vérifier le téléchargement](#2-vérifier-le-téléchargement) avant usage. |
| Audit | La vérification ne fait pas partie d'une exécution et n'est écrite dans aucun journal d'audit ; une vérification échouée ou lente (hors ligne, délai de 5 s) ne bloque jamais l'outil. |
| La désactiver | `RV_NO_UPDATE_CHECK=1` (toute valeur sauf vide ou `0`), ou le fichier `update-check-off` dans `%APPDATA%\Rakvor` (le réglage de RV Hub l'écrit) : désactivée pour tous les outils Rakvor de ce PC. |
| Code | [src/core/src/update.rs](../src/core/src/update.rs) (partagé, identique octet pour octet, par tous les outils Rakvor) |
