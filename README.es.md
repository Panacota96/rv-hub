> La versión de referencia es la inglesa ([README.md](README.md)); esta traducción la sigue.

<p align="center"><img src="assets/brand/rv-mark.png" width="96" alt="Logo RV de Rakvor"></p>

# RV Hub

[English](README.md) · **Español** · [Français](README.fr.md)

<!-- forge:description -->
**Aplicación principal de las herramientas Rakvor.** Encuentra las herramientas instaladas, comprueba sus firmas, las abre sobre una carpeta de caso, muestra el caso de un vistazo y verifica el caso completo.
<!-- /forge:description -->

[![CI](https://github.com/Panacota96/rv-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/Panacota96/rv-hub/actions/workflows/ci.yml)
![License](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-6B00FF)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6)

RV Hub es la ventana que un perito abre primero. Las diez herramientas Rakvor siguen siendo programas separados,
firmados por separado; el hub se sitúa junto a ellas y hace cinco cosas:

1. **Encuentra** las herramientas instaladas (rv-triage, rv-hashinv, rv-pdfauth, rv-imgauth, rv-rsmf, rv-certcheck,
   rv-mailauth, rv-avauth, rv-timeline, rv-report), con su versión y el SHA-256 de cada ejecutable.
2. **Comprueba** la firma Authenticode de cada herramienta, y que su cadena de certificados termina en la raíz de
   Rakvor incluida en el hub (Windows).
3. **Abre** la aplicación de escritorio de una herramienta sobre una carpeta de caso (`<tool>-gui.exe --case-dir
   CASE`), y registra qué ejecutable se inició, sobre qué caso y por quién. RV Triage, que se ejecuta en la máquina
   recolectada, nunca se abre sobre un caso: arranca sin argumentos.
4. **Muestra** un panel del caso en solo lectura: evidencia, ejecuciones, hallazgos por severidad, estado de los sellos
   de tiempo y pasos siguientes sugeridos (qué herramienta aún no ha examinado qué elemento, y cuándo construir o
   reconstruir la línea de tiempo del caso).
5. **Verifica el caso completo** (`rv-hub verify`): el registro del caso, el log de auditoría, el log de revisión y
   los sellos de tiempo de cada ejecución, los enlaces entre ellos y, opcionalmente, de nuevo cada archivo de
   evidencia; luego pide a la herramienta propia de cada ejecución que verifique también sus logs (`<tool>
   verify-log`) y compara las dos respuestas.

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

## Contenido

- [Qué hace y qué no hace](#qué-hace-y-qué-no-hace)
- [Las diez herramientas y cómo se encuentran](#las-diez-herramientas-y-cómo-se-encuentran)
- [Instalar](#instalar)
- [Inicio rápido: aplicación de escritorio](#inicio-rápido-aplicación-de-escritorio)
- [Inicio rápido: línea de comandos](#inicio-rápido-línea-de-comandos)
- [Salidas](#salidas)
- [Documentación](#documentación)
- [Estructura del proyecto](#estructura-del-proyecto)
- [Contribuir, seguridad, licencia](#contribuir-seguridad-licencia)
- [Licencia](#licencia)

## Qué hace y qué no hace

| Hace | No hace |
| --- | --- |
| Listar cada herramienta Rakvor que encuentra, con versión, origen, carpeta y el SHA-256 de cada ejecutable | Instalar, actualizar ni descargar herramientas (solo informa de versiones nuevas, como aviso; el instalador Rakvor Suite está previsto, [rv-hub#2](https://github.com/Panacota96/rv-hub/issues/2)) |
| Comprobar la firma Authenticode de cada ejecutable y fijar su cadena a la raíz de Rakvor incluida (Windows) | Comprobar firmas en Linux o macOS: allí el estado es *no comprobada*, que no es una firma válida |
| No ejecutar nunca `describe` sobre un ejecutable firmado bajo otra raíz, sin firmar o con una firma rota; abrir una herramienta así solo después de que usted lo confirme, registrando antes esa confirmación | Hacer fiable una compilación no fiable: una apertura confirmada se registra como no fiable |
| Abrir la aplicación de escritorio de una herramienta sobre una carpeta de caso | Analizar la evidencia por sí mismo: el análisis es trabajo de las herramientas |
| Mostrar el caso en solo lectura, y sugerir pasos siguientes con su motivo | Crear un caso: **solo la herramienta de ingreso (rv-hashinv) escribe `case.json`**; el botón *Crear caso* del hub inicia rv-hashinv |
| Verificar el registro del caso, cada log de ejecución, log de revisión, token de sello de tiempo y enlace, y (con `--rehash`) cada archivo de evidencia registrado | **Editar, mover o borrar los archivos de otra herramienta**: una ejecución rota se queda como está, para que el perito la explique |
| Pedir a la herramienta propia de cada ejecución su resultado de `verify-log` e informar de cualquier discrepancia (severidad alta) | Probar que los hallazgos de una herramienta son correctos, o que la evidencia es auténtica: la verificación muestra integridad, no contenido |
| Escribir su verificación como una ejecución propia (`runs/rv-hub/<RUN-ID>/`), enlazada en el registro del caso | Escribir cualquier otra cosa en el caso: dos entradas del registro del caso (`run_started`, `run_finished`) son su único cambio fuera de su propia carpeta de ejecución |

## Las diez herramientas y cómo se encuentran

| Herramienta | Rol | Acepta (tabla incorporada) | Repositorio |
| --- | --- | --- | --- |
| **rv-triage** | recolección: se ejecuta desde un soporte extraíble en la máquina Windows investigada y recolecta datos volátiles, colmenas del registro, registros de eventos, prefetch, historial de navegadores y tareas programadas en un paquete con hashes y log de auditoría, que rv-hashinv registra luego en el laboratorio | nada: ni carpeta de caso ni archivo de evidencia; nunca se sugiere, nunca se abre sobre un caso | Panacota96/rv-triage |
| **rv-hashinv** | ingreso: registra la evidencia como `E0001`, `E0002`, …; crea el caso | cualquier archivo | [Panacota96/rv-hashinv](https://github.com/Panacota96/rv-hashinv) |
| **rv-pdfauth** | análisis: señales de autenticidad de PDF | `.pdf`, o contenido que empieza por `%PDF-` | Panacota96/rv-pdfauth |
| **rv-imgauth** | análisis: autenticidad de imágenes (JPEG, PNG, HEIC, WebP) | extensiones de imagen, o bytes mágicos JPEG / PNG / WebP / HEIC / HEIF | [Panacota96/rv-imgauth](https://github.com/Panacota96/rv-imgauth) |
| **rv-rsmf** | conversión: exportaciones de chat a RSMF 2.0 | `.txt` (solo si parece una exportación de chat), `.json`, `.html`, `.htm`, `.msg` (Teams), `.csv` | [Panacota96/rv-rsmf](https://github.com/Panacota96/rv-rsmf) |
| **rv-certcheck** | análisis: certificados, CRL, tokens de sello de tiempo, claves, CSR | `.crt .cer .der .pem .p7b .p7c .p12 .pfx .crl .tsr .tst .key .csr`, o contenido DER / PEM | [Panacota96/rv-certcheck](https://github.com/Panacota96/rv-certcheck) |
| **rv-mailauth** | análisis: señales de autenticidad de correo (.eml, .msg de Outlook, .mbox) | `.eml .mbox .msg`, o un archivo compuesto (`.msg`) / una primera línea `From ` (mbox) | [Panacota96/rv-mailauth](https://github.com/Panacota96/rv-mailauth) |
| **rv-avauth** | análisis: señales de autenticidad de audio y vídeo (MP4/MOV/M4A/3GP, WAV/BWF/RF64, Ogg/Opus, MP3) | esas extensiones, o bytes mágicos ISO-BMFF `ftyp` / RIFF o RF64 `WAVE` / `OggS` / `ID3` | [Panacota96/rv-avauth](https://github.com/Panacota96/rv-avauth) |
| **rv-timeline** | análisis: una línea de tiempo del caso a partir del registro del caso y de las ejecuciones de las demás herramientas (`build --case-dir`) | solo la carpeta del caso (sus archivos `.json`/`.jsonl`), nunca un archivo de evidencia | [Panacota96/rv-timeline](https://github.com/Panacota96/rv-timeline) |
| **rv-report** | análisis: el dictamen pericial compuesto a partir de las ejecuciones verificadas del caso (`assemble --case-dir`) | solo la carpeta del caso, nunca un archivo de evidencia; nunca se sugiere para evidencia, y sus ejecuciones no cuentan para la sugerencia de línea de tiempo | [Panacota96/rv-report](https://github.com/Panacota96/rv-report) |

Un `.msg` de Outlook lo aceptan tanto rv-mailauth como rv-rsmf: la vista del caso lee su clase de mensaje y sugiere
rv-mailauth para un correo (`IPM.Note…`), rv-rsmf para un mensaje de Teams (`IPM.SkypeTeams.…`), y ambos cuando la
clase no se puede leer ([theory.md B10](docs/theory.md#b10-the-dashboard-and-the-suggestion-rules)).

rv-timeline lee la carpeta del caso, nunca un archivo de evidencia. Se sugiere cuando existen ejecuciones completas de
dos o más herramientas de ingreso o de análisis y ninguna ejecución completa de rv-timeline empezó después de que
terminara la más reciente de ellas (`timeline_not_built`, o `timeline_outdated` con las ejecuciones que la línea de
tiempo no cubre). Las propias ejecuciones de verificación de RV Hub no cuentan, y un caso con ejecuciones de menos de
dos de esas herramientas no recibe sugerencia de línea de tiempo.

**Versiones nuevas.** Al arrancar (y con **Actualizar**) el hub consulta la página pública de versiones de cada
herramienta Rakvor en github.com y muestra en cada ficha si hay una versión más reciente publicada, con su página;
`rv-hub tools --check-updates` hace lo mismo desde la línea de comandos (JSON `updates`). Solo aviso: no se descarga
nada y el código de salida no cambia. El ajuste **Buscar versiones nuevas** (o `RV_NO_UPDATE_CHECK=1`) desactiva la
comprobación para todas las herramientas Rakvor del PC ([installation.es.md](docs/installation.es.md#verificación-de-versiones)).

rv-triage (rol `collection`) aparece con la etiqueta "recolección — se ejecuta en el equipo investigado". Nunca se
sugiere y sus ejecuciones nunca cuentan para la línea de tiempo. Abierto desde el hub, arranca sin argumentos, nunca con
`--case-dir`, y la entrada `tool_launched` del log de sesión registra la carpeta de caso que no se pasó
(`case_dir_not_passed`). Un caso vacío dice: "¿Recolectado con RV Triage? Registre la carpeta de su paquete con RV
HashInv."

El descubrimiento busca en cuatro lugares, en este orden, y lista una sola vez un ejecutable encontrado por varias
fuentes, con todas ellas ([theory.md B1](docs/theory.md#b1-discovery)):

1. el registro de desinstalación de Windows, `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{AppId}_is1`,
   para los AppId conocidos de los instaladores de las herramientas;
2. `%LOCALAPPDATA%\Programs\Rakvor\*\` (donde cada instalador de Rakvor pone su herramienta);
3. las carpetas del `PATH` (solo los diez nombres de herramienta conocidos);
4. las carpetas que usted añada (por ejemplo zips portables en una memoria USB), y sus subcarpetas directas.

A cada herramienta firmada por Rakvor se le pide `describe --json` (esquema `rakvor.describe/1`, límite de 10 s) para
saber su versión y qué acepta. Una versión de herramienta sin `describe` se describe con la tabla incorporada del hub
y se muestra con versión desconocida.

## Instalar

**Windows 10/11**: desde la página [Releases](https://github.com/Panacota96/rv-hub/releases):

- `rv-hub-<version>-windows-x64-setup.exe`: instalador por usuario, sin derechos de administrador (grupo *Rakvor* en
  el menú Inicio, `rv-hub` opcional en el PATH), o
- `rv-hub-<version>-windows-x64.zip`: portable; descomprima y ejecute.

Compruebe antes la descarga (SHA256SUMS, procedencia de la compilación, Authenticode contra la raíz de Rakvor), y
espere una advertencia de SmartScreen para la compilación firmada internamente: vea
[docs/installation.es.md](docs/installation.es.md). Desde el código fuente (Rust 1.88+): `cargo build --release --locked`.

## Inicio rápido: aplicación de escritorio

1. Inicie **RV Hub** desde el menú Inicio (*Rakvor → RV Hub*), o `rv-hub-gui.exe`.
2. Pestaña **Herramientas**: compruebe que cada herramienta que necesita tiene un distintivo verde *Firmado por
   Rakvor*. Añada una carpeta portátil si una herramienta está en una memoria USB.
3. Pestaña **Caso**: *Abrir* una carpeta de caso (la carpeta con `case.json`), o *Crear caso*, que inicia rv-hashinv
   sobre una carpeta vacía. Lea la tabla de evidencia, las ejecuciones y los *Pasos siguientes sugeridos*; un clic
   abre la herramienta sugerida sobre el caso.
4. Pestaña **Verificar**: marque *recalcular el hash de la evidencia registrada* si quiere volver a leer la evidencia,
   luego *Iniciar verificación*. *Abrir informe* abre el resultado.

Ventana por ventana: [docs/usage-gui.es.md](docs/usage-gui.es.md).

## Inicio rápido: línea de comandos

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

| Código de salida | `verify` | `tools` | `launch` |
| :-: | --- | --- | --- |
| 0 | ningún hallazgo de severidad alta: el caso se verifica | inventario impreso | herramienta arrancada |
| 1 | error de ejecución (registro del caso bloqueado, salida no escribible) | log de sesión no escribible | no instalada, o no pudo arrancar |
| 2 | error de uso (no es una carpeta de caso, id de evidencia desconocido, …) | error de uso | herramienta desconocida, o sin `case.json` para una herramienta de análisis |
| 3 | al menos un hallazgo de severidad alta | un ejecutable firmado bajo otra raíz, o con una firma inválida | rechazada: no firmada por Rakvor (sin `--yes-untrusted`), o el ejecutable cambió |
| 130 | cancelado (se escriben informes parciales) | | |

Las seis tareas habituales, paso a paso, y cada botón de la aplicación de escritorio:
[docs/quick-guide.es.md](docs/quick-guide.es.md). Cada comando, opción y código de salida:
[docs/usage-cli.md](docs/usage-cli.md) (generado desde `--help`, en inglés). El recorrido completo:
[docs/usage.es.md](docs/usage.es.md). Un caso de muestra real: [examples/](examples/README.md).

## Salidas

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

- **Ejecución de verificación:** `<CASE>\runs\rv-hub\<RUN-ID>\`, enlazada en el registro del caso. Cuando el propio
  registro del caso está roto nunca se extiende, y la ejecución va en su lugar a `--out` (por defecto `.\rakvor-out`).
- **Log de sesión del hub:** cada inventario, apertura, confirmación y acción de la ventana, encadenados por hash, en
  `%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\` (se cambia con `RV_HUB_DATA_DIR`).
- Cada código de hallazgo, su severidad, lo que muestra y lo que no prueba: [docs/reports.md](docs/reports.md).

## Documentación

| Página | Para |
| --- | --- |
| [docs/quick-guide.es.md](docs/quick-guide.es.md) | Las seis tareas habituales (herramientas, resumen del caso, apertura, verify, verify-log y verify-case, timestamp), cada botón de la GUI, códigos de salida |
| [docs/usage.es.md](docs/usage.es.md) | Recorrido completo: herramientas, caso, apertura, verificación, leer el resultado, solución de problemas |
| [docs/usage-gui.es.md](docs/usage-gui.es.md) | La aplicación de escritorio, pestaña por pestaña |
| [docs/usage-cli.md](docs/usage-cli.md) | Cada comando y opción (generado desde `--help`, en inglés) |
| [docs/theory.md](docs/theory.md) | Cómo funciona: parte en lenguaje sencillo para clientes y tribunales, parte pericial para peritos y peritos de la contraparte (en inglés) |
| [docs/admissibility.md](docs/admissibility.md) | Requisitos de Colombia, Francia/UE, ISO/IEC, SWGDE y EE. UU./Reino Unido frente al hub; límites y brechas (borrador pendiente de revisión legal, en inglés) |
| [docs/reports.md](docs/reports.md) | Tipos de informe, cada código de hallazgo con su severidad, lo que muestra y lo que no prueba (en inglés) |
| [docs/contracts.md](docs/contracts.md) | Los formatos que comparten todas las herramientas Rakvor: quién escribe cada archivo, quién lo lee y las reglas para ambos (en inglés) |
| [docs/case-folder.md](docs/case-folder.md) | Qué lee el hub en una carpeta de caso y lo único que escribe (en inglés) |
| [docs/forensic-audit.md](docs/forensic-audit.md) | El rastro de auditoría del hub: log de sesión, ejecución de verificación, cadena de hashes, correspondencia con ISO/IEC 27037 (en inglés) |
| [docs/architecture.md](docs/architecture.md) | Motor, CLI y GUI; descubrimiento, firma, apertura y verificación en diagramas de secuencia (en inglés) |
| [docs/installation.es.md](docs/installation.es.md) | Instalar y verificar el hub, SmartScreen, firmas contra la raíz de Rakvor, dónde quedan los archivos, el instalador Suite previsto |
| [docs/development.md](docs/development.md) | Compilar, probar, CI/CD y publicar (en inglés) |
| [docs/adr/0001-language.md](docs/adr/0001-language.md) | Por qué Rust |

El README, la guía rápida, la guía de uso, la guía de la aplicación de escritorio y la guía de instalación existen
también en español (`.es.md`) y en francés (`.fr.md`); las páginas en inglés son la referencia.

## Estructura del proyecto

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

## Contribuir, seguridad, licencia

- Cómo contribuir: [CONTRIBUTING.md](CONTRIBUTING.md) · Cambios: [CHANGELOG.md](CHANGELOG.md)
- Reportar una vulnerabilidad de forma privada: [SECURITY.md](SECURITY.md)
- Licencia: ver [Licencia](#licencia). Avisos de terceros: [NOTICE](NOTICE).

## Licencia

Código disponible, uso no comercial: [PolyForm Noncommercial 1.0.0](LICENSE). Cualquiera puede usar, estudiar,
modificar y compartir RV Hub con fines no comerciales. Se exige el crédito en todo uso: "RV Hub by Rakvor", y
conservar la línea `Required Notice:` de [LICENSE](LICENSE). El uso comercial (venderlo, servicios pagos, uso en el
trabajo remunerado de una empresa con fines de lucro) requiere una licencia escrita de Rakvor: ver
[COMMERCIAL.md](COMMERCIAL.md). Rakvor conserva todos los derechos comerciales como titular de los derechos de autor.
Los textos de licencia de Rakvor ([COMMERCIAL.md](COMMERCIAL.md), [NOTICE](NOTICE), esta sección) son borradores,
pendientes de verificación por un abogado (*to be verified*; Colombia, Francia), y no constituyen asesoría legal. Los
componentes de terceros conservan sus propias licencias: [NOTICE](NOTICE).
