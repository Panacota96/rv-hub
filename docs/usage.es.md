> La versión de referencia es la inglesa ([usage.md](usage.md)); esta traducción la sigue.

# Guía de uso: del primer inicio a un caso verificado

Esta es la guía completa para un perito que usa RV Hub. Recorre un caso: comprobar las herramientas, abrir el caso,
abrir las herramientas, leer el panel, verificar el caso completo y leer el resultado. Las listas de opciones no se
repiten aquí:

- las seis tareas habituales en resumen, cada botón de la GUI y los códigos de salida: [quick-guide.es.md](quick-guide.es.md);
- cada comando, opción, valor por defecto, ejemplo y código de salida: [usage-cli.md](usage-cli.md) (generado desde `--help`);
- la aplicación de escritorio, pestaña por pestaña: [usage-gui.es.md](usage-gui.es.md);
- qué lee y escribe el hub en un caso: [case-folder.md](case-folder.md);
- por qué funciona cada comprobación: [theory.md](theory.md); valor legal y límites: [admissibility.md](admissibility.md);
- instalar y verificar el hub: [installation.es.md](installation.es.md).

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

## 1. Antes de empezar

| Comprobación | Por qué | Cómo |
| --- | --- | --- |
| El hub es la versión publicada auténtica | "¿Cómo sabe qué ejecutó?" | [installation.es.md](installation.es.md) pasos 2–4 y 6 |
| Trabajar sobre **copias de trabajo verificadas** de la evidencia | Las herramientas son de solo lectura por software, no bloqueadores de escritura | Herramienta de imagen + bloqueador de escritura; anote modelo y número de serie |
| Equipo Windows para la verificación | Las firmas solo se comprueban en Windows | En otro sistema cada herramienta es *not checked* y la verificación cruzada no tiene herramienta firmada a la que preguntar |
| Las herramientas del caso están instaladas y firmadas | La verificación cruzada las necesita | `rv-hub tools --check-signatures` |
| Reloj | Cada log usa el reloj del equipo | Compruebe la sincronización horaria de Windows |
| Sello de tiempo | TSA en línea por defecto para `verify` | `--no-timestamp` sin conexión, luego `rv-hub timestamp`; `--tsa-url` para una TSA cualificada |

## 2. Recorrido

El ejemplo usa el caso de muestra de [`examples/sample/`](../examples/README.md) (`SAMPLE-1`, jurisdicción
colombiana): una carpeta de caso real hecha por rv-hashinv, rv-pdfauth, rv-imgauth y rv-rsmf. Las salidas de abajo
vienen de ejecuciones reales de la compilación actual; las rutas están acortadas.

### 2.1 Comprobar las herramientas

```powershell
rv-hub tools --check-signatures
```

La tabla lista cada herramienta con su versión, su origen (`registry`, `install folder`, `PATH`, `folder`), el estado
de su firma y su carpeta; `--check-signatures` añade una línea por ejecutable con su código de hallazgo. Qué mirar:

- cada herramienta que vaya a usar es `TOOL_SIGNED_RAKVOR`;
- `+builtin` / versión `-`: esa versión no tiene `describe` (o no se ejecutó porque no está firmada por Rakvor); la
  versión y las entradas de cada herramienta vienen de su propio `<tool> describe --json` (`rakvor.describe/1`), y
  `rv-hub describe --json` describe el hub de la misma forma (no toma `--case-dir`: no lee nada);
- la advertencia *"installed under the AppId shared by RV PDFAuth and RV ImgAuth 0.2.0"*: reinstale RV PDFAuth si
  instaló RV ImgAuth 0.2.0 después;
- código de salida 3: un ejecutable está firmado bajo otra raíz o su firma está rota. No use esa copia.

Guarde el inventario con el caso: `rv-hub tools --json > D:\cases\CASE-2026-014\..\tools-2026-11-05.json` (guárdelo
junto al caso, no dentro: el hub nunca añade archivos a un caso fuera de su propia carpeta de ejecución, y usted
tampoco debería).

Una copia portable en una memoria USB: `rv-hub tools --add-folder E:\rakvor-portable` (para esta llamada; `verify`
toma la misma opción para su verificación cruzada), o *Herramientas → Carpetas portátiles* en la GUI (se recuerda).

### 2.2 Crear el caso (ingreso)

El hub nunca crea un caso. En la GUI, *Caso → Crear caso* sobre una carpeta vacía inicia rv-hashinv en ella; desde la
línea de comandos:

```powershell
rv-hub launch rv-hashinv --case-dir D:\cases\CASE-2026-014
```

rv-hashinv se abre con la carpeta del caso preestablecida; registre allí la evidencia (vea la guía de uso de
rv-hashinv). El log de sesión del hub registra `tool_launched` con el SHA-256 del ejecutable y el pid.

Una herramienta de análisis sobre una carpeta sin `case.json` se rechaza (salida 2): *"is not a case folder yet (no
case.json): open it with the intake tool first"*.

### 2.3 Leer el caso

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

Las cifras vienen del propio `statistics.json` de las herramientas, tal cual: es un resumen, no una verificación. Una
sugerencia es una invitación, no un hallazgo. Solo las ejecuciones completas cuentan como que examinaron un elemento.
Un archivo `.txt` se sugiere a rv-rsmf solo cuando su contenido es una exportación de WhatsApp. Los correos (`.eml`,
`.mbox`, o un archivo que empieza con un bloque de cabeceras de correo) se sugieren a rv-mailauth. Un `.msg` de
Outlook va según su clase de mensaje: un correo (`IPM.Note…`) a rv-mailauth, un mensaje de Teams exportado por Purview
(`IPM.SkypeTeams.…`) a rv-rsmf; cuando la clase no se puede leer (un archivo dañado o ausente) o es otra, se sugieren
ambos con el motivo "el tipo de archivo es ambiguo" (`msg_ambiguous`): ábralo con la herramienta que corresponda.
Cuando la evidencia ya no está en su ruta registrada, indique su carpeta para que el hub pueda mirar dentro:
`rv-hub case --case-dir D:\cases\CASE-2026-014 --evidence-dir F:\copies`
([theory.md B10](theory.md#b10-the-dashboard-and-the-suggestion-rules)). rv-timeline lee la carpeta del caso, nunca
un archivo de evidencia. Se sugiere cuando existen ejecuciones completas de dos o más herramientas de ingreso o de
análisis y ninguna ejecución completa de rv-timeline empezó después de que terminara la más reciente de ellas
(`timeline_not_built`, o `timeline_outdated` con las ejecuciones que la línea de tiempo no cubre). Las propias
ejecuciones de verificación de RV Hub no cuentan, y un caso con ejecuciones de menos de dos de esas herramientas no
recibe sugerencia de línea de tiempo. En la muestra, las ejecuciones de cuatro herramientas están completas y aún no
hay línea de tiempo. Decida usted; ignorar una sugerencia no tiene ningún efecto en el caso.

### 2.4 Abrir las herramientas de análisis

```powershell
rv-hub launch rv-pdfauth --case-dir D:\cases\CASE-2026-014
```

Antes de que arranque, el hub calcula el hash del ejecutable de la GUI (debe ser el recién inventariado) y vuelve a
comprobar su firma. Una herramienta no firmada por Rakvor se rechaza (salida 3) salvo con `--yes-untrusted`; la
confirmación se registra antes de que la herramienta arranque, y un rechazo también se registra. Indique como tal una
ejecución hecha con una compilación no fiable.

En la GUI: *Abrir* en la ficha de una herramienta, o el botón de una sugerencia. Una herramienta no fiable, o una
apertura sin caso abierto, pregunta antes.

### 2.5 Verificar el caso completo

```powershell
rv-hub verify --case-dir D:\cases\CASE-2026-014 --rehash --evidence-dir F:\copies --actor "Ana Ruiz"
```

Sobre la muestra (Linux, así que sin herramienta firmada para la verificación cruzada; sin sello de tiempo):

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

Diez elementos: el registro del caso, las cuatro ejecuciones, los cinco archivos de evidencia. Código de salida 0.

- `--rehash` vuelve a leer cada archivo de evidencia registrado; `--evidence E0001,E0002` elige algunos. Sin él, solo
  se comprueba el hash del propio registro.
- `--evidence-dir` indica al hub dónde están ahora las copias, cuando no están en su ruta registrada (se buscan por
  nombre de archivo). La muestra lo necesita: su registro guarda la carpeta temporal que tenía la evidencia en el
  ingreso.
- Una ruta registrada en otro equipo o en un dispositivo no se abre por sí sola, porque la escribió quien creó el
  caso. Indique su carpeta con `--evidence-dir` si confía en esa ubicación; si no, el elemento
  se informa como faltante, con este motivo.
- `--crosscheck auto` (por defecto) pregunta a la herramienta instalada y firmada por Rakvor de cada ejecución.
  `--tool-exe NAME=PATH` usa un ejecutable concreto sea cual sea su firma (registrado como sustitución).
  `--crosscheck off` lo omite.
- `--lang all` escribe informes HTML y PDF en inglés, español y francés; `--sign-cert` firma cada PDF.

En la GUI: la pestaña **Verificar** tiene las mismas opciones; *Iniciar verificación*, luego *Abrir informe*.

### 2.6 Leer el resultado

Empiece por la línea de resumen, luego el informe estadístico, luego el informe técnico de cualquier elemento que no
esté `ok`.

| Línea | Significado |
| --- | --- |
| `(run recorded in the case log)` | el registro del caso estaba íntegro; la verificación queda enlazada como `runs/rv-hub/<RUN-ID>` |
| `(case log broken: not extended)` | el registro del caso falló; no se añadió nada y la ejecución fue a `--out` |
| `runs N (intact …, broken …, not in case log …)` | un conteo por carpeta de ejecución; lea los códigos de cada ejecución rota |
| `evidence re-hashed N (match, differ, missing)` | resultados de `--rehash` |
| `cross-check agree, disagree, not done` | la segunda opinión de la herramienta propia de cada ejecución |

El mismo caso con manipulaciones, de `tests/samples/make_tampered.py` (códigos esperados en
[`examples/sample/expected_findings.json`](../examples/sample/expected_findings.json)):

| Variante | Códigos | Salida |
| --- | --- | :-: |
| limpio, `--rehash` | `RUN_LOG_INTACT` ×4 | 0 |
| una línea del registro del caso editada | `CASE_LOG_BROKEN` (las ejecuciones: sin código; el registro del caso no puede garantizar su longitud) | 3 |
| una entrada de auditoría de la ejecución de rv-pdfauth editada | `RUN_LOG_BROKEN`, `RUN_LOG_INTACT` ×3 | 3 |
| la carpeta de la ejecución de rv-pdfauth borrada | `RUN_LOG_BROKEN`, `RUN_LOG_INTACT` ×3 | 3 |
| la última ejecución quitada del registro del caso (reencadenado) | `RUN_NOT_IN_CASE_LOG`, `RUN_LOG_INTACT` ×3 | 3 |
| log de revisión de rv-imgauth reanclado | `REVIEW_LOG_BROKEN`, `RUN_LOG_INTACT` ×3 | 3 |
| un byte de `contrato.pdf` cambiado, `--rehash` | `EVIDENCE_REHASH_MISMATCH`, `RUN_LOG_INTACT` ×4 | 3 |
| `reports/statistics.json` de la ejecución de rv-pdfauth editado (su log de auditoría intacto) | `RUN_OUTPUT_CHANGED`, `RUN_LOG_INTACT` ×3 (con `--crosscheck auto` y una versión de rv-pdfauth que no recalcula las salidas, como la 0.2.1: también `TOOL_VERIFY_DISAGREES`) | 3 |

El informe técnico de una ejecución rota dice qué falló, p. ej.
`RUN_LOG_BROKEN: audit.jsonl line 1: entry_hash does not match its content (edited entry)`, o para un informe editado
`RUN_OUTPUT_CHANGED: output reports/statistics.json: sha256 differs from audit entry #13 (recorded …, now …): edited
or replaced after the run`. El dato *Recorded outputs re-hashed* de cada ejecución es la línea `outputs: N verified
of M recorded`. Cuando la herramienta propia de la ejecución es una versión cuyo `verify-log` no recalcula las
salidas, responde *intact*: la ejecución recibe también `TOOL_VERIFY_DISAGREES`, y su motivo y el dato de la
verificación cruzada dicen por qué (`RV Hub found 1 recorded output changed (reports/statistics.json); this release
of the tool does not re-hash the outputs its audit log records (no "outputs:" line in its verify-log), so its
"intact" covers the log only`).

### 2.7 Instalar o actualizar una herramienta desde RV Hub

Una herramienta que no está instalada, o que tiene una versión más reciente, se puede instalar desde el hub:
**Instalar la última** o **Actualizar a X.Y.Z** en su tarjeta, **Actualizar RV Hub** junto a la línea de versión
nueva, o `rv-hub install <TOOL>` en la línea de comandos. El hub nunca confía en la descarga por sí sola: el
instalador debe coincidir con el `SHA256SUMS` de la versión y estar firmado bajo la raíz de Rakvor; si no, no se
arranca nada.

En la aplicación de escritorio cada uno de estos botones pregunta primero. Un diálogo muestra el título y el id
de la herramienta, la versión a instalar (y, en una actualización, la instalada), la página de la versión de
donde vienen los archivos y lo que pasará: se descargan de github.com `setup.exe` y `SHA256SUMS`, se comprueban
el SHA-256 y la firma de Rakvor, y luego se abre el instalador normal, donde usted acepta la licencia (para el
propio RV Hub: el hub se cierra después de iniciar su instalador). El diálogo dice también lo que un resultado
correcto no prueba (los límites al final de esta sección). Solo **Instalar** continúa; **Cancelar**, Escape o un
clic fuera del diálogo lo cierra. **Instalar** se escribe en el registro de la sesión (`ui_install_confirmed`)
antes de descargar nada, y no se arranca nada si no se puede escribir; **Cancelar** también se registra
(`ui_install_cancelled`). La línea de comandos no tiene diálogo: `rv-hub install` ya es un comando
explícito.

En una tarjeta no instalada el control de instalación se muestra siempre a plena intensidad, aunque la tarjeta
esté atenuada: **Instalar la última** cuando la comprobación de versiones tiene la última versión; el mismo botón
desactivado con *Comprobando la última versión…* mientras la comprobación sigue; el motivo y **Reintentar** (que
vuelve a lanzar la comprobación) si falló; y una nota de que la instalación desde el hub está desactivada, con
cómo volver a activarla, cuando la comprobación de versiones está desactivada. Mientras se hace la lista de
herramientas (al arrancar) o se actualiza (tras una instalación), ninguna tarjeta ofrece instalar ni actualizar
(una tarjeta aún desconocida dice *Buscando herramientas instaladas…*): hasta conocer la lista, una tarjeta podría
ofrecer instalar una herramienta ya instalada, o actualizar a la versión recién instalada. La versión ya instalada
(o una anterior) nunca se vuelve a instalar desde la aplicación de escritorio: se rechaza y se registra
(`install_not_needed`), como hace `rv-hub install` sin `--reinstall`. Una versión que aparece antes de que se suban
sus archivos responde HTTP 404: la instalación se detiene con `install_failed`, código `not_published`, y el
mensaje dice que vuelva a intentarlo en unos minutos.

```mermaid
flowchart TD
    A["Instalar la última / Actualizar a X.Y.Z / Actualizar RV Hub<br/>(GUI)"] --> ASK{"diálogo de confirmación:<br/>herramienta, versión, página, pasos"}
    ASK -- "Cancelar / Escape" --> NO["ui_install_cancelled<br/>no se descarga nada"]
    ASK -- Instalar --> OK["ui_install_confirmed<br/>(se escribe primero; si no se puede escribir, no se arranca nada)"]
    CLI["rv-hub install TOOL<br/>(comando explícito: sin diálogo)"] --> OFF
    OK --> OFF{"¿comprobación de<br/>versiones desactivada?"}
    OFF -- sí --> STOP["no se contacta nada"]
    OFF -- no --> V["última versión X.Y.Z<br/>(comprobación de versiones)"]
    V --> S["GET SHA256SUMS<br/>github.com/Panacota96/TOOL/releases/download/vX.Y.Z"]
    S --> L{"¿línea para<br/>TOOL-X.Y.Z-windows-x64-setup.exe?"}
    L -- no --> R["install_refused<br/>carpeta de descarga borrada"]
    L -- sí --> D["GET del instalador en una carpeta nueva y vacía<br/>%TEMP%\rv-hub-install-TOOL-ID"]
    D --> H{"¿coincide el SHA-256?"}
    H -- no --> R
    H -- sí --> SIG{"¿firmado bajo la<br/>raíz de Rakvor?"}
    SIG -- no --> R
    SIG -- sí --> RUN["se abre el instalador: usted acepta la licencia<br/>(por usuario, sin derechos de administrador)"]
    RUN --> E["código de salida registrado, carpeta borrada,<br/>lista de herramientas actualizada"]
    RUN -. "el propio rv-hub" .-> Q["RV Hub se cierra para que el instalador pueda reemplazarlo"]
```

```powershell
rv-hub install rv-timeline                    # instalar, o actualizar a la última versión
rv-hub install rv-hub --download-only         # solo descargar y verificar; imprime la ruta del instalador
```

Cada paso queda en el log de sesión del hub (`install_requested`, `install_downloaded` con URL, tamaño y SHA-256,
`install_checksum_checked`, `install_signature_checked`, `install_launched`, `install_finished` con el código de
salida, `install_cleaned`, o `install_refused` / `install_failed` con el motivo; `install_interrupted` cuando la ventana perdió el seguimiento de una instalación y su resultado se desconoce). Las descargas van solo a una carpeta
nueva bajo la carpeta temporal del sistema; no se toca ninguna carpeta de caso ni de evidencia. El interruptor de la
comprobación de versiones (`RV_NO_UPDATE_CHECK=1`, o *Buscar versiones nuevas* sin marcar) también quita los botones
(una tarjeta no instalada lo dice en su lugar) y desactiva el comando. Códigos de salida de `install`: 0 instalado (o verificado con `--download-only`), 1
desactivado, descarga fallida o instalador cancelado, 2 una herramienta que el hub no instala, 3 rechazado (suma de
control o firma).

Límites, por diseño. Cada paso se registra antes del siguiente: si el log de sesión no se puede escribir, la
instalación se detiene antes de la siguiente descarga o del arranque (salida 1). **Actualizar RV Hub** está
desactivado mientras se ejecuta una verificación (actualizar cierra el hub); si una empezó durante la descarga, el
hub sigue abierto tras arrancar el instalador y le pide que lo cierre después. Cuando el hub se cierra para su propia
actualización escribe antes `install_handed_over`: el instalador queda en marcha, su código de salida no se
registra y su carpeta de descarga la borra una instalación posterior cuando tiene más de 24 h. Cerrar la ventana
con el instalador de una herramienta abierto escribe `install_left_running` por las mismas razones. Una descarga,
redirecciones incluidas, dispone de 15 minutos en total. Con `--download-only` el instalador se verifica al
descargarlo, no cuando usted lo arranca más tarde: arránquelo pronto, o vuelva a ejecutar el comando.

Qué muestra un resultado correcto, y qué no. Muestra que el instalador es el archivo que lista el `SHA256SUMS` de
esa versión y que está firmado bajo la raíz de Rakvor. La firma muestra que Rakvor lo firmó, no qué herramienta ni
qué versión contiene (la versión viene de la comprobación de versiones y del nombre del archivo). No prueba que la
versión misma sea sana: `SHA256SUMS` viene de la misma versión, así que quien controle la cuenta de GitHub o la
clave de firma supera las dos comprobaciones. Las comprobaciones protegen frente a la red, los servidores de
descarga y un archivo modificado. Una herramienta que ya está en la última versión (o en una más reciente) no se
vuelve a instalar: los botones no aparecen y `rv-hub install` no hace nada sin `--reinstall`. La revocación del
certificado de firma no se comprueba (como en toda comprobación de firma del hub), y el bloqueo cubre el
`setup.exe` descargado, no los archivos temporales de instalación que este desempaqueta.

## 3. Interpretar cada hallazgo

| Código | Severidad | Qué hacer |
| --- | --- | --- |
| `CASE_LOG_BROKEN` | high | Averigüe qué cambió (el informe técnico lo nombra). El caso no se extiende hasta que se explique y se restaure desde una copia verificada; no lo entregue así. |
| `RUN_LOG_BROKEN` | high | No se puede confiar en los informes de esa ejecución hasta que se explique; si existe una copia de la carpeta de la ejecución en otro lugar (p. ej. la copia de entrega), compárela. Volver a ejecutar la herramienta crea una nueva ejecución; no repara la antigua. |
| `REVIEW_LOG_BROKEN` | high | Solo está en duda el registro de lo que se consultó tras la ejecución; el log propio de la ejecución se comprueba aparte. |
| `RUN_NOT_IN_CASE_LOG` | high | Una carpeta de ejecución que el caso nunca anunció: copiada desde otro lugar, o con sus entradas del registro del caso quitadas. Averigüe su origen. |
| `RUN_OUTPUT_CHANGED` | high | Un informe, registro o exportación de la ejecución ya no tiene el hash que registró su log de auditoría (se nombra, con ambos hashes). No use ese archivo; compárelo con la copia de entrega y explique el cambio. El log propio de la ejecución puede estar íntegro. |
| `TOOL_VERIFY_DISAGREES` | high | Dos implementaciones de la misma comprobación no coinciden. Cuando su motivo dice que la versión de la herramienta no recalcula las salidas, el `RUN_OUTPUT_CHANGED` del hub en la misma ejecución es la explicación: actualice la herramienta y vuelva a verificar. No confíe en el caso hasta que un desarrollador haya examinado ambas; infórmelo a ingeniería de Rakvor con la carpeta de la ejecución. |
| `EVIDENCE_REHASH_MISMATCH` | high | El archivo encontrado no es idéntico bit a bit al elemento registrado. Compruebe que `--evidence-dir` apunta a las copias correctas; si es así, la evidencia cambió después del ingreso. |
| `EVIDENCE_MISSING` | high | No se encontró o es ilegible. Indique su carpeta con `--evidence-dir`, o explique dónde está el elemento. |
| `UNKNOWN_LOG_FORMAT` | medium | Un log que el hub no conoce; no se comprueba. Identifique qué herramienta lo escribió. |
| `TIMESTAMP_PENDING` | low | Ejecute `<tool> timestamp <run>/logs` (o `rv-hub timestamp` para una ejecución del hub) cuando haya conexión. |
| `CROSSCHECK_UNAVAILABLE` | info | Instale la herramienta (firmada) en el equipo de verificación, o acepte que solo se aplica la comprobación del hub; indíquelo. |
| `TOOL_CHANGED_SINCE_DISCOVERY` | medium | El ejecutable de la herramienta cambió (o perdió su firma de Rakvor) después de descubrirse, así que no se ejecutó. Actualice la pestaña Herramientas (o vuelva a ejecutar la CLI, que descubre de nuevo), compruebe el nuevo ejecutable y vuelva a verificar. |
| `RUN_LOG_INTACT` | info | La verificación no encontró ninguna entrada editada, borrada o reordenada ni ninguna salida registrada modificada. Lea también los demás códigos de la misma ejecución. Para HashInv, consulte también la verificación de entrega más abajo. |

El motivo de verificación cruzada "same verdict at chain level; this tool's verify-log does not check truncation
against the case log" no es un problema: es la diferencia conocida entre herramientas (rv-hub#21), que solo se da para
rv-pdfauth y rv-imgauth (todas las demás herramientas se comparan con el resultado completo), vea
[theory.md B6](theory.md#b6-the-cross-check-rule-two-verdicts).

Texto completo (muestra / no prueba) de cada código: [reports.md](reports.md#finding-codes).

### Verificar una entrega de Triage

Incluso con `--rehash`, Hub solo puede volver a comprobar las evidencias registradas. Si faltaba un archivo antes de la recepción, el registro de HashInv puede estar intacto aunque el paquete esté incompleto. En `logs/audit.jsonl` de la ejecución verificada, localice la entrada `collection_linked`. Compare el identificador de ejecución de la recogida, `verification`, `problems` y los recuentos con el registro de entrega. Conserve las advertencias de Triage. En RV Report, siga la referencia de `COLLECTION_OUTPUT_MISSING` hasta la línea citada. Si el archivo nunca llegó, no hay ningún elemento registrado cuyo hash se pueda recalcular.

## 4. Sellos de tiempo

**El sello de tiempo está activado por defecto.** Al final de cada ejecución de `verify`, el hub envía la cabeza de su
propia cadena (un SHA-256, nada más del caso) a la TSA, por defecto `http://timestamp.digicert.com` (`--tsa-url` para
otra, p. ej. una TSA cualificada). Esa solicitud es el único acceso a la red de `verify`; `--no-timestamp` o
`RV_NO_TIMESTAMP=1` la desactiva para laboratorios sin conexión. Cuando no se alcanza la TSA, la ejecución termina con
`timestamp_pending`; más tarde:

```powershell
rv-hub timestamp D:\cases\CASE-2026-014\runs\rv-hub\<RUN-ID>\logs
```

Para cada token que registra el log de auditoría de una ejecución (y cualquier archivo de token junto a él que ninguna
entrada registra), el hub comprueba el hash que cubre y la firma CMS de la TSA; un token registrado cuyo `.tsr` o
`.json` falta hace que el log no se verifique. La cadena de certificados de la TSA se valida (restricciones de ruta
incluidas) solo contra un paquete de CA que usted indique; sin él la salida dice "chain not checked". La revocación
nunca se comprueba: establézcala aparte con evidencia CRL/OCSP que cubra `genTime`
([theory.md B9](theory.md#b9-timestamps-what-the-hub-checks-and-what-it-does-not)):

```powershell
rv-hub verify --case-dir D:\cases\CASE-2026-014 --tsa-ca C:\certs\tsa-roots.pem
rv-hub verify-log D:\cases\CASE-2026-014\runs\rv-hub\<RUN-ID>\logs --tsa-ca C:\certs\tsa-roots.pem
```

`verify-case` también comprueba la firma de la TSA, y la cadena con `--tsa-ca`.

## 5. Verificar un log, el registro propio del hub, un caso rápidamente

```powershell
rv-hub verify-log D:\cases\CASE-2026-014\runs\rv-hub\<RUN-ID>\logs      # chain, timestamps, review log, truncation
rv-hub verify-log "$env:LOCALAPPDATA\Rakvor\RV Hub\logs\<SESSION-ID>"   # a hub session log
rv-hub verify-case D:\cases\CASE-2026-014                               # quick, write-free case check
python3 tests\verify_chain.py D:\cases\CASE-2026-014\runs\rv-hub\<RUN-ID>\logs   # independent check
```

Una ruta en una carpeta compartida de red la escribió quien creó el caso, así que ninguna herramienta la abre por sí
sola. `verify-case` la nombra y solo la abre con `--allow-network-paths`. Una ejecución que toma su evidencia del
registro se detiene y dice de qué elemento se trata: agregue ese archivo, o su carpeta, a las entradas. `verify-log`
sin `--tsa-ca` imprime `truncation not excluded`, porque cualquiera puede crear un sello de tiempo.

`verify-log` sobre una ejecución de un caso imprime también la línea de truncamiento, p. ej.
`truncation: the final entry #47 is anchored by the case log (run_finished)`. Sobre un log de sesión dice
`truncation not detectable without a timestamp or case record`. `verify-case` difiere de `verify` en un punto que
importa: informa de una carpeta de ejecución no anunciada como advertencia (salida 0), donde `verify` levanta
`RUN_NOT_IN_CASE_LOG` (salida 3) ([case-folder.md](case-folder.md#verify-and-verify-case)).

## 6. Solución de problemas

### Códigos de salida

| Código | `verify` | `tools` | `case` | `launch` |
| :-: | --- | --- | --- | --- |
| 0 | ningún hallazgo alto | inventario impreso | resumen impreso | herramienta arrancada |
| 1 | error de ejecución (registro del caso bloqueado, salida no escribible) | log de sesión no escribible | la carpeta no tiene `case.json` (el resumen se imprime igualmente) | no instalada, no pudo arrancar, log de sesión no escribible |
| 2 | error de uso (no es una carpeta de caso, `--case` equivocado, id de evidencia desconocido, `--tool-exe` mal formado) | error de uso | la carpeta no existe | herramienta desconocida, o sin `case.json` para una herramienta de análisis |
| 3 | al menos un hallazgo alto | una firma bajo otra raíz, o inválida | — | rechazada: no fiable sin `--yes-untrusted`, o ejecutable cambiado |
| 130 | cancelado (se escriben informes parciales) | | | |

### Mensajes

| Mensaje | Causa y solución |
| --- | --- |
| `… is not a case folder (no case.json)` | Carpeta equivocada, o el caso nunca se creó: créelo con rv-hashinv. |
| `the case folder … belongs to case X, not Y` | `--case` nombra otro caso. |
| `stale case lock … held by … for more than 10 minutes` | Una herramienta falló mientras añadía. Si ninguna herramienta trabaja en el caso, borre `case-log.lock` a mano. |
| `the case log fails verification: a broken case is never extended` | Esperado con `CASE_LOG_BROKEN`; la ejecución está en `--out`. |
| `the executable is not Rakvor-signed (unsigned): confirm to launch it anyway` | Compilación de desarrollo o versión sin firmar; use una versión firmada, o `--yes-untrusted` a sabiendas. |
| `the executable changed since it was inventoried` | El archivo se reemplazó después de hacer la lista: actualice (*Actualizar*, o vuelva a ejecutar el comando). |
| `CROSSCHECK_UNAVAILABLE … is not installed on this workstation` | Instale la herramienta, o `--tool-exe`. En Linux ninguna herramienta está "firmada por Rakvor". |
| `verify-log exited with N` | El `verify-log` de esa herramienta no devolvió ni 0 ni 3 (error de uso, versión antigua): verificación cruzada no hecha. |
| Todas las herramientas *Firma no válida* en un equipo de Rakvor | Posiblemente la raíz de Rakvor no está accesible para construir la cadena en esta máquina ([installation.es.md](installation.es.md#4-comprobar-las-firmas-contra-la-raíz-de-rakvor)). |
