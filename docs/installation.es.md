> La versión de referencia es la inglesa ([installation.md](installation.md)); esta traducción la sigue.

# Instalación y verificación (Windows 10/11)

RV Hub se ejecuta **localmente** en el equipo Windows 10 u 11 (x64) del perito. No necesita derechos de administrador
ni entorno de ejecución (runtime de C estático). Su acceso a la red es el sello de tiempo RFC 3161 opcional de una
ejecución de verificación y la verificación opcional de versiones. Esta página cubre: obtener una versión, **probar que
es la compilación auténtica**, la advertencia de SmartScreen, la comprobación de las firmas contra la raíz de Rakvor,
la instalación (zip portable o instalador por usuario), el self-test de la primera ejecución, dónde guarda el hub su
log de sesión y sus ajustes, las propias herramientas, el instalador Rakvor Suite previsto, la compilación desde el
código fuente y la desinstalación.

Por qué importa la verificación: un tribunal puede preguntar cómo sabe que el programa que ejecutó es aquel cuyo
código revisó un experto. Los pasos 2–4 y 6 dan esa respuesta; conserve su salida con el expediente
([admissibility.md](admissibility.md#examiner-checklist-before-relying-on-a-verification), paso 1, en inglés).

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

## Requisitos

| Elemento | Requisito |
| --- | --- |
| Sistema operativo | Windows 10 u 11, x64 (`MinVersion=10.0`, `ArchitecturesAllowed=x64compatible`). Linux: compilar desde el código fuente; la comprobación de firma es entonces *not checked* ([theory.md B2](theory.md#b2-the-signature-check)). |
| Derechos | Usuario estándar. El instalador es por usuario (`PrivilegesRequired=lowest`). |
| Disco | Los dos ejecutables y la documentación (unos pocos MB). Una ejecución de verificación escribe unos 11 archivos de informe por elemento para un idioma. |
| Gráficos | Ninguno: la GUI también funciona en máquinas virtuales sin controlador de GPU (renderizado por software). |
| Red | Ninguna, salvo la solicitud opcional de sello de tiempo de `verify` (ver el [paso 8](#8-uso-sin-red-y-en-equipos-aislados)) y las verificaciones opcionales de versiones (fila siguiente, y `rv-hub tools --check-updates`). |
| Verificación de versiones | Opcional, solo aviso: la aplicación de escritorio al arrancar y `rv-hub update-check` leen la página pública de la última versión en github.com ([Verificación de versiones](#verificación-de-versiones)); `RV_NO_UPDATE_CHECK=1` la desactiva. |
| Las herramientas Rakvor | Se instalan por separado (sus propios instaladores o zips portables), o más adelante con el instalador Rakvor Suite ([paso 10](#10-el-instalador-rakvor-suite-previsto)). El hub funciona sin ellas; entonces no tiene nada que abrir y la verificación cruzada no está disponible. |

## 1. Descarga

Desde la página GitHub Releases de `Panacota96/rv-hub`:

| Archivo | Qué es |
| --- | --- |
| `rv-hub-X.Y.Z-windows-x64-setup.exe` | Instalador Inno Setup, por usuario |
| `rv-hub-X.Y.Z-windows-x64.zip` | Portable: `rv-hub.exe`, `rv-hub-gui.exe`, README, LICENSE, COMMERCIAL.md, NOTICE, CHANGELOG, `docs/`, `examples/` |
| `SHA256SUMS` | SHA-256 del zip, del instalador y del SBOM (formato `sha256sum`) |
| `sbom.cdx.json` | Lista de materiales de software CycloneDX |

Póngalos en una carpeta, p. ej. `C:\Rakvor\downloads\rv-hub-0.1.0\`.

## 2. Verificar la descarga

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

Cada archivo descargado debe imprimir `OK`. `SHA256SUMS` viene del mismo flujo de trabajo y no está atestado; el paso 3
es la comprobación más fuerte.

## 3. Verificar la procedencia de la compilación

Cada zip e instalador lleva una atestación de procedencia de compilación de GitHub: una declaración firmada de que ese
archivo exacto lo compiló el flujo de publicación del repositorio a partir de un commit dado.

```powershell
gh attestation verify .\rv-hub-0.1.0-windows-x64.zip --repo Panacota96/rv-hub
gh attestation verify .\rv-hub-0.1.0-windows-x64-setup.exe --repo Panacota96/rv-hub
```

Anote el flujo de trabajo y el commit que nombra. Para un laboratorio aislado, verifique en una máquina conectada y
lleve los archivos verificados en un soporte protegido contra escritura.

## 4. Comprobar las firmas contra la raíz de Rakvor

Rakvor firma sus versiones con un **certificado interno de firma de código** cuya CA raíz es
`packaging/signing/rakvor-code-signing-root.cer` (en el árbol de código e instalada en las máquinas de Rakvor). El flujo
de publicación firma `rv-hub.exe`, `rv-hub-gui.exe` y el instalador solo cuando está configurado el secreto de firma
(`SIGN_PFX_BASE64`; SHA-256 con un sello de tiempo RFC 3161), y prueba entonces en el ejecutor que las firmas
encadenan a esa raíz (`signtool verify /pa`). La firma solo lleva el certificado de firma (la hoja): el flujo de
publicación nombra la raíz con `signtool sign /ac`, pero signtool deja una raíz autofirmada fuera del bloque de firma.
En una máquina donde está instalada la raíz de Rakvor, Windows construye la cadena desde su almacén. En una máquina sin
ella, Windows no puede construir la cadena (`CERT_E_CHAINING`); RV Hub la vuelve a construir entonces él mismo con la
raíz que fija como única raíz de confianza (misma hoja, la hora de firma, uso de firma de código obligatorio), así que
una versión de Rakvor sigue siendo `SignedRakvor` para el hub aunque Windows la considere no fiable. La revocación no
se comprueba ([theory.md B2](theory.md#b2-the-signature-check)).

La huella SHA-256 de la raíz, el valor que el hub lleva compilado y con el que compara:

```text
dc9ba1a2fcd4f0633c5214b7cceb25bed8f3f7d9ebaf111590250cbcaa83df60
```

Compruebe un ejecutable (el instalador antes de ejecutarlo; `rv-hub.exe` y `rv-hub-gui.exe` tras extraerlos o
instalarlos) con PowerShell. Esto construye la cadena como lo hace Windows e imprime el SHA-256 de su raíz:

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

| Resultado | Significado |
| --- | --- |
| `Valid` y SHA-256 de la raíz `dc9ba1a2…df60` | Firmado por Rakvor e íntegro |
| `UnknownError` / "not trusted" y SHA-256 de la raíz `dc9ba1a2…df60` | Firmado por Rakvor e íntegro, pero la raíz de Rakvor no está instalada en este Windows: instálela (abajo) o acepte que SmartScreen y Windows lo consideren no fiable. El hub lo acepta: fija la raíz, no usa el almacén de Windows |
| SHA-256 de la raíz distinto | **No** es una compilación de Rakvor: no la use |
| `HashMismatch` | Modificado después de firmarse: no lo use |
| `NotSigned` | Compilado sin el secreto de firma: no apto para casos |

Para **Windows** (y la comprobación de PowerShell de arriba) la cadena solo puede terminar en la raíz de Rakvor si esa
raíz está instalada en las *Entidades de certificación raíz de confianza* del usuario o de la máquina: la firma no la
lleva. Sin ella, `Get-AuthenticodeSignature` informa `UnknownError` y la comprobación de arriba no puede mostrar la
raíz; compruebe con el archivo de la raíz (`X509Chain` con `CustomRootTrust`, como hace la verificación de la
publicación) o instale la raíz. RV Hub no necesita que esté instalada (fija la raíz y construye la cadena él mismo).
Para instalarla solo para el usuario actual:

```powershell
Import-Certificate -FilePath .\rakvor-code-signing-root.cer -CertStoreLocation Cert:\CurrentUser\Root
```

Windows pide confirmación y muestra la huella SHA-1 del certificado; compare el SHA-256 del certificado
(`(Get-FileHash .\rakvor-code-signing-root.cer).Hash`, que es el SHA-256 de sus bytes DER) con el valor de arriba antes
de aceptar.

Después de instalar, el hub hace la misma comprobación para cada herramienta que encuentra:
`rv-hub tools --check-signatures` (paso 7).

## 5. Instalar

### 5a. Zip portable

```powershell
Unblock-File .\rv-hub-0.1.0-windows-x64.zip
Expand-Archive .\rv-hub-0.1.0-windows-x64.zip -DestinationPath C:\Rakvor\tools\rv-hub-0.1.0
C:\Rakvor\tools\rv-hub-0.1.0\rv-hub.exe --version
```

Mantenga una carpeta por versión, para poder volver a ejecutar una verificación pasada con la versión exacta registrada
en su `environment.json`.

### 5b. Instalador (por usuario, sin administrador)

Ejecute `rv-hub-X.Y.Z-windows-x64-setup.exe` (asistente en inglés, español o francés). Instala en
`%LOCALAPPDATA%\Programs\Rakvor\RV Hub\`, crea un grupo **Rakvor** en el menú Inicio (*RV Hub* y *RV Hub
documentation*) y ofrece dos tareas: **Add the rv-hub command to PATH** (PATH del usuario, marcada en la primera
instalación) y un icono en el escritorio. Su AppId es `{703D49A5-7B83-4C62-A97F-ED13C341CC23}`, distinto del de cada
herramienta. Abra una terminal nueva después para que se aplique el PATH.

Sin asistencia:

```powershell
.\rv-hub-0.1.0-windows-x64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS="addtopath"
```

El instalador copia los ejecutables, README, LICENSE, COMMERCIAL.md, NOTICE, CHANGELOG, `docs\` y la evidencia de
muestra; la carpeta del caso de muestra y los scripts están en el zip y en el árbol de código.

### 5c. SmartScreen

Windows SmartScreen juzga una descarga por la **reputación** del certificado de su editor. El certificado de firma de
código de Rakvor es privado, así que no tiene reputación pública, y SmartScreen muestra *"Windows protegió su PC"* para
el instalador y el primer inicio de los ejecutables, aunque estén bien firmados.

Solo después de pasar los pasos 2–4: *Más información → Ejecutar de todas formas*. La advertencia no dice nada sobre la
integridad del archivo; lo dicen SHA256SUMS, la procedencia y la raíz de Rakvor. Instalar la raíz de Rakvor (paso 4)
hace que Windows muestre el editor, pero no da por sí solo reputación ante SmartScreen.

## 6. Self-test de la primera ejecución y muestra

```powershell
rv-hub --version
rv-hub self-test
```

`self-test` imprime `PASS` para md5, sha1, sha256, sha512, sha3-256 y blake3 (respuestas conocidas para `"abc"`),
código de salida 0.

Luego verifique el caso de muestra (una carpeta de caso real hecha por las herramientas, ver
[examples/](../examples/README.md)) desde el zip portable:

```powershell
$env:RV_NO_TIMESTAMP = "1"           # optional: no TSA request
.\examples\sample\run.ps1 -Bin .\rv-hub.exe
```

Esperado: el self-test, luego `DONE`, **10 elementos** (el registro del caso, cuatro ejecuciones, cinco archivos de
evidencia), **hallazgos high 0, medium 0, low 0, info 4**, códigos `RUN_LOG_INTACT`, `case: SAMPLE-1 … runs 4
(intact 4 …) | evidence re-hashed 5 (match 5 …)`, luego `OK … chain intact` de `verify-log`, y
`hashes.csv matches expected_hashes.csv (5 files: size, SHA-256, MD5)`; código de salida 0. El script trabaja sobre
una copia en `examples\sample\out\`; el caso versionado nunca cambia. Se ejecuta con `--crosscheck off`, así que la
verificación cruzada no forma parte de esta comprobación.

Conserve la salida de la consola como registro de esta verificación.

## 7. Las herramientas Rakvor

Instale cada herramienta desde su propia versión publicada, comprobada de la misma forma (pasos 2–4). El instalador de
cada herramienta la pone en `%LOCALAPPDATA%\Programs\Rakvor\<Título de la herramienta>\`, donde el hub la encuentra;
una copia portable se encuentra cuando se añade su carpeta (*Herramientas → Carpetas portátiles*, o `--add-folder`).
Luego:

```powershell
rv-hub tools --check-signatures
```

Cada ejecutable que vaya a usar debe mostrar `TOOL_SIGNED_RAKVOR`. `tools` sale con 3 cuando algún ejecutable está
firmado bajo otra raíz o tiene una firma inválida. Guarde el inventario con el caso: `rv-hub tools --json > tools.json`.

**rv-imgauth 0.2.0 y rv-pdfauth comparten un AppId de instalador** (`{B2454915-…}`), heredado por error. Instalar uno
puede actualizar o desinstalar el otro. Si instaló RV ImgAuth 0.2.0 después de RV PDFAuth, **reinstale RV PDFAuth**; el
hub muestra esta advertencia para una herramienta encontrada bajo esa clave. rv-imgauth usa su propio AppId desde la
0.2.1.

## 8. Uso sin red y en equipos aislados

El hub no tiene telemetría ni verificación de licencia, y no descarga herramientas. Además de las verificaciones
opcionales de versiones ([Verificación de versiones](#verificación-de-versiones), y `rv-hub tools --check-updates`),
su único acceso saliente es la solicitud RFC 3161 de `rv-hub verify` (un HTTP POST de un hash de 32 bytes, por defecto
`http://timestamp.digicert.com`).

| Para desactivar el sello de tiempo | Cómo |
| --- | --- |
| Una verificación | `--no-timestamp` |
| Cada ejecución de la CLI en la sesión o en el PC | `$env:RV_NO_TIMESTAMP = "1"` (o una variable de entorno del usuario) |
| GUI | desmarque *Sello de tiempo confiable* en la pestaña Verificar |

Con el sello de tiempo activado pero sin red, la ejecución termina con `timestamp_pending`; más tarde
`rv-hub timestamp <log folder>` lo añade. `--tsa-url` elige una TSA interna o cualificada. El sello de tiempo solo es
cualificado en el sentido de eIDAS si la dirección de la TSA es la de un prestador cualificado de servicios de
confianza (QTSP) inscrito en una lista de confianza de la UE; la dirección por defecto (DigiCert) no lo es
(*to be verified*: por verificar con un abogado). Abrir herramientas, `describe` y `verify-log` son arranques de
procesos locales, no accesos a la red.

## 9. Dónde quedan las cosas

| Qué | Ubicación |
| --- | --- |
| Programa (instalador) | `%LOCALAPPDATA%\Programs\Rakvor\RV Hub\` (`rv-hub.exe`, `rv-hub-gui.exe`, `docs\`, `examples\sample\evidence\`, `unins000.exe`) |
| Programa (portable) | la carpeta que extrajo |
| **Carpeta de datos del hub** | `%LOCALAPPDATA%\Rakvor\RV Hub\` (se cambia con `RV_HUB_DATA_DIR`; Linux: `$XDG_DATA_HOME/rakvor/rv-hub` o `~/.local/share/rakvor/rv-hub`) |
| **Log de sesión** | `<hub data>\logs\<SESSION-ID>\audit.jsonl`, `audit.log`, `environment.json`: un log encadenado por hash por cada proceso del hub (inventarios, aperturas, confirmaciones, acciones de la ventana). Compruébelo con `rv-hub verify-log <esa carpeta>` |
| **Ajustes** (GUI) | `<hub data>\settings.json` (`rakvor.hub-settings/1`: carpetas portátiles añadidas, casos recientes, idioma de la interfaz). Si la carpeta de datos no se puede escribir, se usa `%TEMP%\rakvor-rv-hub\` y la ventana lo dice; si ninguna se puede escribir, los ajustes duran solo la sesión |
| Ejecuciones de verificación | `<CASE>\runs\rv-hub\<RUN-ID>\`; cuando el registro del caso está roto, `--out` (por defecto `.\rakvor-out`, relativo a la carpeta actual): `logs\<RUN-ID>\`, `reports\<RUN-ID>\` |
| Certificado de firma | donde usted lo guarde; solo se registran su ruta, su sujeto y su huella SHA-256, nunca la contraseña |

La CLI escribe un log de sesión para `tools` y `launch`; `case`, `describe` y `verify` no (una verificación escribe su
propio log de ejecución en el caso). La GUI inicia un log de sesión por ventana; cuando no puede crearlo, la ventana lo
dice y se rechaza cada apertura, porque una apertura debe quedar registrada.

## 10. El instalador Rakvor Suite previsto

Aún no está disponible: se sigue en [rv-hub#2](https://github.com/Panacota96/rv-hub/issues/2). El plan es un único
`rakvor-suite-<version>-setup.exe` que instale RV Hub y las herramientas:

```mermaid
flowchart LR
    C["suite/components.toml<br/>tool → version + zip SHA-256"] --> D["release job 'suite'<br/>download the tool zips<br/>(RAKVOR_SUITE_TOKEN)"]
    D --> K{"SHA256SUMS match?<br/>every exe chains to<br/>the Rakvor root?"}
    K -- no --> F["Fail closed:<br/>no suite, hub installer only"]
    K -- yes --> B["Bundle hub + tools<br/>Inno Setup"]
    B --> S["Sign the suite installer"]
```

- `suite/components.toml` fija la versión de cada herramienta y el SHA-256 de su zip publicado;
- el trabajo de publicación descarga esos zips, comprueba `SHA256SUMS` y la firma de cada ejecutable contra la raíz de
  Rakvor, empaqueta y firma el instalador de la suite, y falla de forma segura ante cualquier discrepancia;
- **necesita el secreto del repositorio `RAKVOR_SUITE_TOKEN`**: un token de grano fino con acceso de lectura a los
  repositorios de las herramientas. Sin él el trabajo se omite y solo se publica el instalador del hub.

Ni `suite/` ni el trabajo `suite` existen en esta versión.

## 11. Compilar desde el código fuente para auditores

| Elemento | Versión |
| --- | --- |
| Rust | fijada por [rust-toolchain.toml](../rust-toolchain.toml): **1.97.0** (rustup la selecciona dentro del árbol de código); mínimo `rust-version = "1.88"` |
| Enlazador de Windows | Visual Studio 2022 Build Tools (MSVC + Windows SDK); CRT estático fijado en `.cargo/config.toml` |
| Opcional | Python 3 (biblioteca estándar) para `tests/verify_chain.py`; `pyhanko` para las pruebas de firma de PDF |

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

`--locked` se niega a compilar si `Cargo.lock` tuviera que cambiar, así que el conjunto de dependencias es igual a
`environment.json` → `dependencies` y al SBOM. No se garantiza que los ejecutables sean idénticos bit a bit a los
publicados (datos del momento del enlace); la atestación de procedencia vincula el binario publicado al commit, y la
ejecución de la muestra demuestra la equivalencia funcional.

## 12. Desinstalar

- **Instalador:** *Configuración → Aplicaciones → Aplicaciones instaladas → RV Hub → Desinstalar*, o `unins000.exe` en
  la carpeta del programa. La entrada del PATH del usuario no se quita en esta versión:

  ```powershell
  $dir = "$env:LOCALAPPDATA\Programs\Rakvor\RV Hub"
  $p = [Environment]::GetEnvironmentVariable("Path", "User").Split(";") | Where-Object { $_ -and $_ -ne $dir }
  [Environment]::SetEnvironmentVariable("Path", ($p -join ";"), "User")
  ```

- **Portable:** borre la carpeta.
- **Se conservan a propósito:** la carpeta de datos del hub (`%LOCALAPPDATA%\Rakvor\RV Hub\`: logs de sesión y
  ajustes) y cada carpeta de caso. Los logs de sesión forman parte del registro de qué compilaciones de herramientas se
  abrieron sobre qué caso; archívelos con los casos antes de borrarlos.

## 13. Problemas de instalación

| Síntoma | Causa y solución |
| --- | --- |
| SmartScreen "Windows protegió su PC" | Certificado privado, sin reputación ([5c](#5c-smartscreen)). Tras los pasos 2–4: *Más información → Ejecutar de todas formas*. |
| Todas las herramientas muestran *Firma inválida* aunque son versiones de Rakvor | RV Hub antes de la 0.6.1 necesitaba la raíz de Rakvor instalada en Windows (las firmas solo llevan la hoja): actualice RV Hub, o instale la raíz (paso 4) y actualice la lista. *Firmado por otra raíz* con otra huella significa que no es una compilación de Rakvor. |
| Todas las herramientas muestran *Firma no comprobada* | No es Windows. Las firmas solo se comprueban en Windows. |
| Falta una herramienta en la lista | No está en el registro, en `%LOCALAPPDATA%\Programs\Rakvor\*\`, en el `PATH` (solo nombres conocidos) ni en una carpeta añadida: añada su carpeta. |
| Una herramienta muestra versión desconocida, "+builtin" | Esa versión no tiene `describe`, o no se ejecutó (no firmada por Rakvor). Se usa la tabla incorporada. |
| RV PDFAuth desapareció tras instalar RV ImgAuth | AppId compartido de rv-imgauth 0.2.0: reinstale RV PDFAuth ([paso 7](#7-las-herramientas-rakvor)). |
| La ventana dice que no se pudo crear ningún log de sesión, y se rechazan las aperturas | No se pudo crear ningún log de sesión (carpeta de datos y carpeta temporal no escribibles). Corrija los permisos o fije `RV_HUB_DATA_DIR`. |
| `self-test` imprime `FAIL` | No use esta compilación; vuelva a descargar y repita los pasos 2–4. |

## Verificación de versiones

¿Hay una versión más reciente publicada? La herramienta puede decírselo; nunca se actualiza sola.

| | |
| --- | --- |
| Cuándo | La aplicación de escritorio comprueba una vez al arrancar, en segundo plano (solo aparece una banda con la página de la versión cuando existe una versión más reciente). La CLI solo comprueba con `rv-hub update-check` (`--json` para scripts; salida 0 = última, 3 = versión más reciente, 1 = no se pudo comprobar). Ningún otro comando contacta la red para esto. RV Hub comprueba cada herramienta que lista. |
| Qué se envía | Un HTTPS GET de `https://github.com/Panacota96/rv-hub/releases/latest` (se lee la redirección, no se sigue) con `User-Agent: rv-hub/<version>` y ninguna otra cabecera, cookie ni parámetro: nada sobre el caso, la evidencia, el perito o la máquina. |
| Qué hace | Nombra la versión más reciente y su página. Nunca descarga ni instala nada: descargue la versión y verifíquela (`SHA256SUMS`, cadena Authenticode hasta la raíz de Rakvor) como en [Verificar la descarga](#2-verificar-la-descarga) antes de usarla. |
| Auditoría | La comprobación no forma parte de una ejecución y no se escribe en ningún log de auditoría; una comprobación fallida o lenta (sin red, 5 s de espera máxima) nunca bloquea la herramienta. |
| Desactivarla | `RV_NO_UPDATE_CHECK=1` (cualquier valor salvo vacío o `0`), o el archivo `update-check-off` en `%APPDATA%\Rakvor` (lo escribe el ajuste de RV Hub): desactivada para todas las herramientas Rakvor de este PC. |
| Código | [src/core/src/update.rs](../src/core/src/update.rs) (compartido, idéntico byte a byte, por todas las herramientas Rakvor) |
