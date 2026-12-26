> La versión de referencia es la inglesa ([quick-guide.md](quick-guide.md)); esta traducción la sigue.

# Guía rápida

RV Hub es la puerta de entrada de la suite Rakvor. Encuentra las herramientas Rakvor instaladas y comprueba que cada
una está firmada por Rakvor, muestra un resumen en solo lectura de una carpeta de caso (evidencia, ejecuciones,
hallazgos, qué hacer después), abre la aplicación de escritorio de una herramienta sobre el caso y verifica el caso
completo: el registro del caso, el log de auditoría y las salidas registradas de cada ejecución, los sellos de tiempo,
opcionalmente de nuevo la evidencia, y una verificación cruzada que pide a la herramienta de cada ejecución que
verifique también sus logs. Nunca abre ni cambia la evidencia, y lo único que escribe en un caso es su propia
ejecución de verificación. Como todas las herramientas Rakvor, reporta **señales, no veredictos**: un caso íntegro
muestra que la verificación no encontró ninguna entrada editada, borrada o reordenada ni
ninguna salida cambiada, no que la evidencia o un hallazgo sean ciertos. Esta página cubre las seis
tareas habituales. La guía completa es [usage.es.md](usage.es.md), y cada opción está en [usage-cli.md](usage-cli.md).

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

## Dos formas de usarlo

| Modo | Programa | Cuándo usarlo |
| --- | --- | --- |
| Aplicación de escritorio (GUI) | `rv-hub-gui.exe` (menú Inicio: *RV Hub*) | Windows 10/11. Tres pestañas: **Herramientas**, **Caso** y **Verificar**. |
| Línea de comandos (CLI) | `rv-hub.exe` | Scripts y las mismas tareas: `tools`, `case`, `launch`, `verify` y los comandos de logs. |

Ambos usan el mismo motor. Una verificación desde la pestaña Verificar y desde `rv-hub verify` da los mismos
hallazgos.

## Aplicación de escritorio: qué hace cada botón

Cada acción se escribe, con su hora, en el log de sesión del hub
(`%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\audit.jsonl`). Las opciones de Verificar van además al log de
auditoría de la propia ejecución de verificación cuando empieza.

| Botón o casilla | Qué hace | Qué escribe |
| --- | --- | --- |
| **Herramientas**, **Caso**, **Verificar** (pestañas) | Cambian entre las tres vistas. | `ui_tab_selected` |
| **Actualizar** (pestaña Herramientas) | Vuelve a buscar las herramientas instaladas (programas instalados, `%LOCALAPPDATA%\Programs\Rakvor`, el `PATH`, las carpetas añadidas). | `ui_tools_refreshed`, `ui_tools_listed` |
| **Buscar versiones nuevas (todas las herramientas Rakvor)** | Pregunta una vez a github.com por la última versión de cada herramienta (la comprobación misma no descarga nada; los botones **Instalar la última** y **Actualizar a %{latest}** que trae solo descargan al hacer clic). | `ui_release_check_changed` |
| **Instalar la última** o **Actualizar a %{latest}** (en la tarjeta de una herramienta, por ejemplo **Actualizar a 0.4.4**) | Aparece cuando la herramienta no está instalada, o cuando la comprobación de versiones encontró una más reciente. Descarga de github.com el instalador de la versión y `SHA256SUMS`, comprueba el SHA-256 y la firma de Rakvor, y luego abre el instalador: usted mismo acepta la licencia. Pregunta primero (el diálogo de instalación, abajo). La lista de herramientas se actualiza al terminar. En una tarjeta no instalada el botón conserva toda su intensidad: desactivado con *Comprobando la última versión…* mientras la comprobación sigue; sustituido por el motivo y **Reintentar** si la comprobación falló, o por una nota de que la instalación desde el hub está desactivada cuando la comprobación de versiones está desactivada. Oculto en una tarjeta instalada al día. Mientras se hace o se actualiza la lista de herramientas (al arrancar, tras una instalación) ninguna tarjeta lo ofrece (*Buscando herramientas instaladas…*); una instalación de la versión ya instalada se rechaza (`install_not_needed`). Archivos de la versión aún no publicados (HTTP 404): el aviso dice que vuelva a intentarlo en unos minutos. | `ui_install_clicked`, luego (tras **Instalar**) `install_requested`, `install_downloaded`, `install_checksum_checked`, `install_signature_checked`, `install_launched`, `install_finished`, `install_cleaned` (o `install_refused` / `install_failed`) |
| **Reintentar** (en una tarjeta no instalada, cuando la comprobación de versiones falló) | Vuelve a lanzar la comprobación de versiones de todas las herramientas. | `ui_release_check_retried` |
| **Instalar**, **Cancelar** (diálogo de instalación) | El diálogo que abren **Instalar la última**, **Actualizar a %{latest}** y **Actualizar RV Hub** muestra el título y el id de la herramienta, la versión a instalar (y la instalada), la página de la versión y lo que pasará (descargar `setup.exe` y `SHA256SUMS`, comprobar el SHA-256 y la firma de Rakvor, abrir el instalador normal; para el hub, el hub se cierra), y lo que un resultado correcto no prueba: `SHA256SUMS` viene de la misma versión, así que quien controle la cuenta de GitHub o la clave de firma pasa las dos comprobaciones; la firma no dice qué herramienta ni qué versión; la revocación no se comprueba (detalles en [usage.es.md](usage.es.md) 2.7). **Instalar** lo inicia; **Cancelar** o Escape no inicia nada. **Instalar** se escribe antes de descargar nada, y no se inicia nada si no se puede escribir; **Cancelar** también se registra. La línea de comandos (`rv-hub install`) no tiene diálogo: ya es un comando explícito. | `ui_install_confirmed`, `ui_install_cancelled` |
| **Actualizar RV Hub** (junto a la línea de versión nueva, arriba) | Pregunta primero (diálogo de instalación) y luego hace la misma descarga y las mismas comprobaciones para el instalador de RV Hub; una vez abierto el instalador, RV Hub se cierra para que el instalador pueda reemplazarlo. Desactivado mientras se ejecuta una verificación. | las mismas entradas `install_*`, luego `install_handed_over` y `hub_closing_for_update` |
| **Abrir** (en la ficha de una herramienta) | Abre la aplicación de escritorio de la herramienta sobre el caso abierto (`--case-dir`); RV Triage siempre se abre sin caso. Antes se vuelve a calcular el hash del ejecutable y a comprobar su firma. | `ui_launch_clicked`, luego `tool_launched` |
| **Abrir**, **Entiendo el riesgo, abrir**, **Cancelar** (diálogo de apertura) | Confirman una apertura sin caso, o de una herramienta no firmada por Rakvor (indicando el riesgo), o la cancelan. | `ui_launch_without_case_confirmed`, `ui_launch_untrusted_confirmed`, `ui_launch_cancelled` |
| **Examinar…**, **Añadir** y **Quitar** (*Carpetas portátiles*) | Añaden una carpeta donde buscar (por ejemplo una versión descomprimida en una memoria USB), o la quitan. Las carpetas añadidas se recuerdan. | `ui_folder_added`, `ui_folder_removed` |
| **Examinar…** y **Abrir** (pestaña Caso), un caso **Recientes**, o una carpeta soltada sobre la ventana | Abren una carpeta de caso (la que contiene `case.json`). La vista es de solo lectura. | `ui_case_opened` |
| **Actualizar** y **Cerrar** (pestaña Caso) | Vuelven a leer el caso (también al recuperar el foco la ventana), o lo cierran. | `ui_case_refreshed`, `ui_case_closed` |
| **Examinar…** junto a **Crear caso** (y **Crear caso**) | Inicia RV HashInv sobre una carpeta vacía: la herramienta de ingreso crea `case.json`; RV Hub nunca lo escribe. | `ui_create_case_clicked` |
| **Examinar…** junto a **Copias de la evidencia en** | La carpeta donde está ahora la evidencia, cuando ya no está en su ruta registrada (compartida con la pestaña Verificar). | `ui_case_evidence_dir_changed` |
| **Abrir %{tool}** (uno por paso sugerido, por ejemplo **Abrir RV Timeline**) | Abre la herramienta sugerida sobre el caso. | `ui_launch_clicked`, luego `tool_launched` |
| **Ir a Verificar** (primer paso cuando el registro del caso está roto) | Abre la pestaña Verificar con este caso. | `ui_tab_selected` |
| **Copiar comando** (bajo un sello de tiempo pendiente) | Copia el comando `timestamp` de esa ejecución, para pegarlo en una terminal con conexión. No se ejecuta nada. | - |
| **Recalcular también el hash de las evidencias registradas** (pestaña Verificar) | Vuelve a leer cada elemento registrado y lo compara con el registro. | `ui_rehash_changed` |
| **Pedir también a la herramienta de cada ejecución que verifique sus registros (herramientas instaladas y firmadas por Rakvor)** | La verificación cruzada (activada por defecto). | `ui_crosscheck_changed` |
| **Examinar…** junto a **CA de la TSA** | Comprueba también la cadena de certificados de la TSA de cada token contra esas raíces. | `ui_tsa_ca_changed` |
| Casillas de algoritmos de hash (*2. Algoritmos de hash (elija 1 o 2)*), idioma de los informes, perito, id del caso | Los ajustes de la ejecución de verificación. | `ui_hash_selection_changed`, `ui_language_changed` |
| **Sello de tiempo RFC 3161**: **Solicitarlo (envía solo un hash)** (casilla) y la dirección de la TSA (*4. Confianza*) y **Examinar…** junto a **Certificado de firma (.p12/.pfx)** | Sellar el log de auditoría de la ejecución de verificación; firmar cada PDF con su certificado (su **Contraseña del certificado** solo se guarda en memoria y nunca se registra). El formato de custodia se elige en la misma sección. | `ui_timestamp_changed`, `ui_signing_certificate_changed`, `ui_jurisdiction_changed` |
| **Iniciar verificación** | Inicia la verificación con los ajustes mostrados. | `ui_verify_started` (y `ui_start_clicked` en la ejecución) |
| **Cancelar** | Detiene la verificación. | `ui_cancel_clicked` |
| **Abrir informe**, **Abrir carpeta de la ejecución** | Abren la página de estadísticas o `<case>/runs/rv-hub/<RUN-ID>`. | `ui_report_opened`, `ui_run_folder_opened` |
| **Cerrar** (junto a un aviso) | Cierra el aviso (un aviso largo se ajusta al ancho de la ventana). | Nada |
| **Cómo usar** (barra superior, junto a las pestañas) | Abre la ayuda de la pestaña actual: para qué sirve, los pasos, cada campo (obligatorio u opcional, valor por defecto, qué escribir, qué lo hace no válido) y lo que escribe. Cambie a la ayuda de otra pestaña arriba del panel; **Cerrar** o Escape lo cierra; **Abrir la guía** pide al sistema que abra esta página desde la carpeta de instalación. Los campos obligatorios llevan ` *` en la ventana, y cada campo muestra su significado al pasar el ratón. | `ui_help_opened`, `ui_help_screen_selected`, `ui_help_guide_opened`, `ui_help_closed` |

El selector **Idioma de la interfaz** (arriba a la derecha) se registra como `ui_interface_language_changed`.

## Ayuda en la aplicación: los campos de cada pestaña

El mismo texto que el panel **Cómo usar**, generado desde `i18n/es.json` (sección `help`): una prueba falla si ambos difieren.

<!-- help:begin (generated from i18n help data: do not edit by hand) -->

### Herramientas

Lista las herramientas Rakvor instaladas en este PC, comprueba que cada una está firmada por Rakvor y abre una herramienta sobre el caso abierto. También puede instalar o actualizar una herramienta desde su versión oficial.

1. Lea cada tarjeta: versión, dónde se encontró y la insignia de firma (Firmado por Rakvor, Sin firma, Firmado por otra raíz, Firma no válida).
2. Para una copia portátil (por ejemplo en una memoria USB), escriba su carpeta en Añadir una carpeta portátil y pulse Añadir.
3. Abra antes un caso en la pestaña Caso si la herramienta debe trabajar sobre él, y pulse Abrir en la tarjeta de la herramienta.
4. Confirme en el diálogo cuando no hay caso abierto o la herramienta no está firmada por Rakvor (lea antes el riesgo).
5. Para instalar o actualizar, deje activa la búsqueda de versiones, pulse Instalar la última o Actualizar a &lt;versión&gt;, lea el diálogo y pulse Instalar. Los botones Instalar la última y Actualizar de las tarjetas solo aparecen cuando se ha completado la lista de herramientas instaladas.

| Campo (como se ve) | Qué significa | ¿Obligatorio? | Qué escribir | No es válido si |
| --- | --- | --- | --- | --- |
| **Idioma de la interfaz** | Idioma de las etiquetas de la ventana y de esta ayuda. No cambia el idioma de los informes. | Opcional (por defecto: inglés, o el último idioma elegido) | Elija English, Español o Français en la lista (arriba a la derecha). | - |
| **Buscar versiones nuevas (todas las herramientas Rakvor)** | Activa o desactiva la búsqueda de versiones de todas las herramientas Rakvor de este PC: una consulta por herramienta a su página pública de versiones en github.com. Desactivada, también oculta los botones de instalar y actualizar. | Opcional (por defecto: marcada, salvo si RV_NO_UPDATE_CHECK=1 o si se desactivó antes) | Marque o desmarque. | - |
| **Actualizar** | Vuelve a buscar las herramientas instaladas (programas instalados, %LOCALAPPDATA%\Programs\Rakvor, el PATH y las carpetas añadidas) y vuelve a consultar las versiones. | Botón | Haga clic. | - |
| **Abrir** | Abre la aplicación de escritorio de la herramienta sobre el caso abierto (--case-dir), o sin caso si no hay ninguno; RV Triage siempre se abre sin caso. Antes se vuelve a calcular el hash del ejecutable y a comprobar su firma. | Botón | Haga clic (desactivado si la herramienta no está instalada). | Se rechaza si el ejecutable cambió desde que se listó. |
| **Abrir** | El diálogo de apertura, para abrir sin caso, una herramienta de recolección o una herramienta no firmada por Rakvor: Abrir (o Entiendo el riesgo, abrir) inicia la herramienta, Cancelar no inicia nada. Su respuesta queda registrada. | Botón | Lea el diálogo y haga clic en Abrir o Cancelar (Escape cancela). | - |
| **Instalar la última** | Instalar la última (herramienta no instalada) o Actualizar a &lt;versión&gt; (hay una versión más nueva): descarga de github.com el instalador y SHA256SUMS de la versión, comprueba el SHA-256 y la firma de Rakvor, y abre el instalador normal. | Botón | Haga clic y confirme en el diálogo de instalación. | Se rechaza si el SHA-256 no coincide con SHA256SUMS o la firma no se encadena a la raíz Rakvor. Se rechaza la instalación de la misma versión o de una anterior. Para reinstalar, use rv-hub install &lt;tool&gt; --reinstall. |
| **Reintentar** | Vuelve a buscar las versiones de todas las herramientas después de un fallo (por ejemplo sin red). | Botón | Haga clic. | - |
| **Instalar** | El diálogo de instalación: la herramienta, la versión, la página de la versión, los pasos y lo que una comprobación correcta no prueba. Instalar inicia la descarga; Cancelar o Escape no inicia nada. Instalar se registra antes de descargar nada. | Botón | Lea el diálogo y haga clic en Instalar o Cancelar. | Instalar está desactivado mientras corre otra instalación, si la búsqueda de versiones está desactivada o (RV Hub) mientras corre una verificación. |
| **Actualizar RV Hub** | Aparece arriba cuando hay una versión más nueva de RV Hub: la instala igual y RV Hub se cierra para que el instalador pueda reemplazarlo. | Botón | Haga clic y confirme en el diálogo de instalación. | Desactivado mientras corre una verificación. |
| **Añadir una carpeta portátil** | Una carpeta con una copia portátil de una herramienta Rakvor (por ejemplo una versión descomprimida en una memoria USB). Se recuerda y se busca en cada actualización. | Opcional (por defecto: ninguna carpeta añadida) | Una ruta de carpeta, por ejemplo E:\rakvor-portable; pulse Añadir o Intro, o use Examinar... | No es una carpeta existente, o ya está añadida. |
| **Quitar** | Quita una carpeta añadida de la lista; la carpeta no se toca. | Botón | Haga clic en Quitar junto a la carpeta. | - |

Qué escribe y muestra:

- Registro de la sesión: %LOCALAPPDATA%\Rakvor\RV Hub\logs\&lt;SESSION-ID&gt;\audit.jsonl (cada clic, apertura y paso de instalación con su hora UTC), con audit.log y environment.json en la misma carpeta.
- Ajustes: %LOCALAPPDATA%\Rakvor\RV Hub\settings.json (carpetas añadidas, casos recientes, idioma de la interfaz).
- En pantalla: una tarjeta por herramienta con su versión, origen, ruta, insignia de firma y línea de versión; las aperturas e instalaciones terminan con un aviso.
- Desde esta pantalla no se escribe nada en una carpeta de caso; una instalación descarga en una carpeta temporal que borra una instalación posterior.

### Caso

Muestra un resumen de solo lectura de una carpeta de caso: ID del caso, formato de custodia, comprobación del registro del caso, evidencias registradas, cada ejecución de herramienta con sus hallazgos y los próximos pasos sugeridos. No se cambia nada en la carpeta del caso.

1. Escriba o busque la carpeta del caso (la que tiene case.json) y pulse Abrir, elija un caso en Recientes o suelte la carpeta sobre la ventana.
2. Lea la cabecera (ID del caso, formato de custodia, comprobación del registro del caso) y luego las tablas Evidencias y Ejecuciones.
3. Si la evidencia se movió, rellene Copias de la evidencia en con la carpeta donde está ahora.
4. Use los botones Abrir &lt;herramienta&gt; de Próximos pasos sugeridos para abrir la herramienta adecuada sobre el caso.
5. Sin caso todavía: escriba una carpeta vacía junto a Crear caso y pulse Crear caso; RV HashInv se abre para crearlo.

| Campo (como se ve) | Qué significa | ¿Obligatorio? | Qué escribir | No es válido si |
| --- | --- | --- | --- | --- |
| **Carpeta del caso** | La carpeta del caso que se muestra: la que contiene case.json, creada por la herramienta de ingreso (RV HashInv). | Obligatorio | Una ruta de carpeta, por ejemplo E:\CASE-014; pulse Abrir o Intro, use Examinar..., un caso de Recientes, o suelte la carpeta sobre la ventana. | No es una carpeta. Una carpeta sin case.json se abre con el aviso de que todavía no es un caso. |
| **Recientes** | Las carpetas de caso abiertas antes en este PC (guardadas en settings.json). | Opcional (por defecto: ninguno hasta abrir un caso) | Elija una en la lista. | - |
| **Actualizar** | Vuelve a leer la carpeta del caso (también se hace cuando la ventana recupera el foco). | Botón | Haga clic (aparece con un caso abierto). | - |
| **Cerrar** | Cierra la vista del caso; no se escribe nada. | Botón | Haga clic (aparece con un caso abierto). | - |
| **Crear caso** | Una carpeta vacía o nueva para un caso nuevo. RV Hub nunca escribe case.json: abre RV HashInv (la herramienta de ingreso), que crea allí el caso. | Opcional (por defecto: vacío (no se crea nada)) | Una ruta de carpeta, por ejemplo E:\CASE-015, y pulse Crear caso. | Vacío, un archivo en vez de una carpeta, una carpeta que ya es un caso o que no está vacía, o RV HashInv no instalado. |
| **Copias de la evidencia en** | Dónde están ahora las copias de la evidencia cuando ya no están en su ruta registrada: las sugerencias y el recálculo de hash leen allí los archivos. Compartido con la pestaña Verificar. | Opcional (por defecto: vacío (las rutas registradas)) | Una ruta de carpeta, por ejemplo E:\copias, o Examinar...; déjelo vacío si la evidencia está donde se registró. | Una carpeta que no existe se rechaza y el campo vuelve a mostrar el valor anterior. |
| **Abrir &lt;tool&gt;** | Abre la herramienta sugerida sobre el caso (un botón por sugerencia, por ejemplo Abrir RV Timeline). | Botón | Haga clic. | - |

Qué escribe y muestra:

- No se escribe nada en la carpeta del caso: la vista es de solo lectura.
- Registro de la sesión: %LOCALAPPDATA%\Rakvor\RV Hub\logs\&lt;SESSION-ID&gt;\audit.jsonl registra cada caso abierto, actualizado o cerrado y cada herramienta abierta.
- En pantalla: la cabecera del caso, la tabla Evidencias (ID, archivo, tamaño, examinado por), la tabla Ejecuciones (herramienta, ID de ejecución, hora, hallazgos A/M/B/I, sello de tiempo, estado), los hallazgos por gravedad, los problemas al leer el caso y las sugerencias.
- El caso se vuelve a leer cuando la ventana recupera el foco (una herramienta puede haber añadido una ejecución).

### Verificar

Verifica todo el caso: el registro del caso, el registro de auditoría y las salidas registradas de cada ejecución, los sellos de tiempo, opcionalmente otra vez la evidencia, y una verificación cruzada por la propia herramienta de cada ejecución. Un caso íntegro indica que la verificación no encontró ninguna entrada editada, borrada o reordenada ni ninguna salida modificada (el truncamiento y la reescritura completa de un registro requieren un anclaje externo: el registro del caso o un sello de tiempo), no que un hallazgo sea cierto.

1. Rellene Carpeta del caso (sigue al caso abierto en la pestaña Caso).
2. Elija las opciones: recalcular el hash de la evidencia, la verificación cruzada, una CA de la TSA, uno o dos algoritmos de hash.
3. Indique el idioma de los informes, el perito y (opcional) el ID del caso; revise el formato de custodia, el sello de tiempo confiable y el certificado de firma opcional.
4. Pulse Iniciar verificación y siga la barra de progreso; Cancelar la detiene y escribe informes parciales.
5. Lea el resumen y la tabla Resultados, y pulse Abrir informe o Abrir carpeta de la ejecución.

| Campo (como se ve) | Qué significa | ¿Obligatorio? | Qué escribir | No es válido si |
| --- | --- | --- | --- | --- |
| **Carpeta del caso** | La carpeta del caso que se verifica (la que contiene case.json). | Obligatorio | Una ruta de carpeta, por ejemplo E:\CASE-014, o Examinar...; se rellena con el caso abierto en la pestaña Caso. | Vacía (Iniciar verificación queda desactivado), no es una carpeta de caso, o un ID del caso de otro caso. |
| **Recalcular también el hash de las evidencias registradas** | Vuelve a leer cada archivo de evidencia registrado y compara sus hashes con el registro. | Opcional (por defecto: sin marcar) | Marque para recalcular (más lento con evidencia grande). | - |
| **Copias de la evidencia en** | Dónde están ahora las copias de la evidencia, para el recálculo, si no están en su ruta registrada. Compartido con la pestaña Caso. | Opcional (por defecto: vacío (las rutas registradas)) | Una ruta de carpeta o Examinar... (activo cuando el recálculo está marcado). | Con el recálculo marcado, la verificación no puede iniciarse si la ruta no apunta a una carpeta existente. La ruta introducida permanece en el campo para que pueda corregirla. |
| **Pedir también a la herramienta de cada ejecución que verifique sus registros (herramientas instaladas y firmadas por Rakvor)** | Pide a la herramienta de cada ejecución (instalada y firmada por Rakvor) que verifique también sus registros, e informa si no coincide. | Opcional (por defecto: marcada) | Marque o desmarque. | - |
| **CA de la TSA** | Certificados raíz PEM o DER para comprobar la cadena del certificado de la TSA de cada sello de tiempo (--tsa-ca). | Opcional (por defecto: vacío (cadena no comprobada)) | Un archivo .pem, .crt, .cer o .der, o Examinar...; déjelo vacío para no comprobar la cadena. | Un archivo que no existe o no se puede leer: el inicio se rechaza con un mensaje. |
| **2. Algoritmos de hash (elija 1 o 2)** | Los algoritmos de hash del recálculo y de los archivos de la propia ejecución. | Obligatorio | Marque uno o dos de md5, sha1, sha256, sha512, sha3-256, blake3 (sha256 al inicio); con dos marcados los demás se desactivan. | Ningún algoritmo o más de dos (la última casilla no se puede desmarcar). |
| **Idioma de los informes** | Idioma de los informes: English, Español, Français o los tres. | Opcional (por defecto: El idioma de la interfaz) | Elija en la lista. | - |
| **Carpeta de salida si el registro del caso está roto** | Dónde se escribe la ejecución solo si el registro del caso está roto; si no, siempre va a la carpeta del caso. | Opcional (por defecto: rakvor-out) | Una ruta de carpeta, por ejemplo D:\rakvor-out. | - |
| **Perito** | Su nombre tal como queda en el registro de auditoría y en los informes. | Opcional (por defecto: su usuario de Windows) | Texto libre, por ejemplo Perito 1. | - |
| **ID del caso** | El identificador del caso, comprobado con case.json. | Opcional (por defecto: vacío (el ID de case.json)) | Texto, por ejemplo CASE-2026-014; déjelo vacío para usar el ID del propio caso. | Un ID de otro caso se rechaza. |
| **Formato de custodia** | El formato de custodia que acompaña los informes: Colombia (Fiscalía) o Francia (scellé). | Opcional (por defecto: Colombia) | Elija en la lista. | - |
| **Sello de tiempo confiable** | Añade un sello de tiempo confiable (RFC 3161) al registro de auditoría de la ejecución, desde la dirección de TSA indicada. | Opcional (por defecto: marcada, la dirección de TSA de DigiCert) | Marque, y deje o escriba la dirección de la TSA (una URL http:// o https://). | TSA inalcanzable: la ejecución sigue y una advertencia indica que falta el sello (añádalo después con rv-hub timestamp). |
| **Certificado de firma (.p12/.pfx)** | Su certificado PKCS#12 (.p12 o .pfx): cada informe PDF se firma con él. El archivo debe contener una clave privada RSA. | Opcional (por defecto: vacío (PDF sin firma)) | Una ruta de archivo o Examinar...; déjelo vacío para PDF sin firma. La ruta escrita se aplica cuando el campo pierde el foco o se pulsa Entrar. | Un archivo que no existe: el inicio se rechaza con un mensaje. |
| **Contraseña del certificado** | La contraseña del certificado de firma. Solo se guarda en memoria, nunca en un registro. | Opcional (por defecto: vacía) | La contraseña del certificado. | Una contraseña incorrecta: el certificado no se puede abrir y se muestra un error. |
| **Iniciar verificación** | Inicia la verificación con los ajustes mostrados; quedan bloqueados mientras corre. | Botón | Haga clic (activo cuando Carpeta del caso está rellena). | - |
| **Cancelar** | Detiene la verificación tras el elemento en curso; se escriben informes parciales y la cancelación queda en el registro de auditoría. | Botón | Haga clic (aparece mientras corre). | - |
| **Abrir informe** | Abre la página de estadísticas (informe HTML) de la ejecución. | Botón | Haga clic después de la ejecución. | - |
| **Abrir carpeta de la ejecución** | Abre la carpeta de los resultados: &lt;CASE&gt;\runs\rv-hub\&lt;RUN-ID&gt;, o la carpeta de salida cuando el registro del caso está roto. | Botón | Haga clic después de la ejecución. | - |

Qué escribe y muestra:

- La ejecución de verificación: &lt;CASE&gt;\runs\rv-hub\&lt;RUN-ID&gt;\logs (audit.jsonl, audit.log, hashes.csv, environment.json, timestamp-SEQ.tsr/.json) y &lt;CASE&gt;\runs\rv-hub\&lt;RUN-ID&gt;\reports (statistics.json, .html y .pdf por idioma, una carpeta por elemento).
- case-log.jsonl de la carpeta del caso recibe run_started y run_finished de esta ejecución; no se cambia ningún archivo de evidencia ni nada más del caso.
- Solo cuando el registro del caso está roto se escribe la ejecución en Carpeta de salida.
- En pantalla: progreso, tiempo transcurrido y restante, conteos por gravedad, códigos de hallazgo, la tabla Resultados (elemento, tipo, estado, hallazgos) y las advertencias.
- Registro de la sesión: %LOCALAPPDATA%\Rakvor\RV Hub\logs\&lt;SESSION-ID&gt;\audit.jsonl registra las opciones y el inicio; las opciones también van al registro de auditoría de la propia ejecución.

La evidencia nunca se modifica: las herramientas Rakvor solo la leen. Cada resultado es una señal, no un veredicto: dice lo que se observó, no lo que prueba.
<!-- help:end -->

## Tarea 1: Listar las herramientas instaladas

1. Compruebe la compilación una vez en este PC: `rv-hub self-test` debe imprimir `PASS` para cada algoritmo (código
   de salida 0).
2. Liste las herramientas; añada `--add-folder` para una carpeta portátil, `--check-signatures` para el detalle de
   cada firma, `--check-updates` para preguntar a github.com por las últimas versiones, `--json` para scripts:

   ```powershell
   rv-hub tools
   ```

3. Lea la tabla. En un equipo con tres versiones antiguas de Rakvor instaladas (rutas de instalación acortadas a
   `%LOCALAPPDATA%`), imprime:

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

**Qué escribe:** solo el log de sesión del hub (`%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\`, o
`RV_HUB_DATA_DIR`), con el SHA-256 de cada ejecutable. No se escribe ninguna carpeta de caso.

**Cómo leer el resultado:** `signed (Rakvor)` significa una firma Authenticode válida que encadena a la raíz de
Rakvor. Un ejecutable sin firmar (una compilación de desarrollo) da una línea de advertencia y el código de salida 0;
un ejecutable firmado bajo otra raíz o cuya firma no se verifica da el código de salida 3: no use esa copia. Una
herramienta cuyo `describe` falla (una versión antigua) se describe con la tabla incorporada, con una línea que lo
dice.

Opciones de tools:

| Opción | Qué fija |
| --- | --- |
| `--add-folder` | Buscar también herramientas en esta carpeta y sus subcarpetas (repítala para varias). |
| `--check-signatures` | Imprimir la firma de cada ejecutable (estado, hallazgo, motivo o huella de la raíz). |
| `--check-updates` | Preguntar a github.com por la última versión de cada herramienta (solo aviso). |
| `--json` | Un objeto JSON para scripts. |
| `--lang` (`-l`) | Idioma del texto impreso: en, es o fr. |
| `--actor` (`-a`) | Nombre escrito en el log de sesión. |

## Tarea 2: Leer el resumen de un caso

1. Indique a `case` la carpeta del caso (la que contiene `case.json`); añada `--evidence-dir` cuando las copias de la
   evidencia ya no estén en su ruta registrada, `--add-folder` para usar las herramientas de una carpeta portátil en
   las sugerencias:

   ```powershell
   rv-hub case --case-dir case
   ```

2. Lea el resumen. Sobre una copia del caso de muestra (`examples\sample\case`) en `case`:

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

**Qué escribe:** nada. La carpeta del caso se lee, nunca se cambia.

**Cómo leer el resultado:** es un resumen, no una verificación: la comprobación del registro del caso es rápida, y
los hallazgos son los conteos propios de las herramientas. Cada sugerencia dice por qué; nunca sustituye el criterio
del perito. `--json` imprime un objeto `rakvor.hub-case/1`. El código de salida 1 significa que la carpeta no tiene
`case.json` (el resumen se imprime igualmente); el código de salida 2, una carpeta que no existe.

Opciones de case:

| Opción | Qué fija |
| --- | --- |
| `--case-dir` | La carpeta del caso. Obligatoria. |
| `--evidence-dir` | Dónde están ahora las copias de la evidencia (se buscan por nombre de archivo). |
| `--add-folder` | Usar también las herramientas de esta carpeta para las sugerencias. |
| `--json` | Un objeto `rakvor.hub-case/1`. |
| `--lang` (`-l`) | Idioma del texto impreso y de los motivos de las sugerencias. |

## Tarea 3: Abrir una herramienta sobre el caso

1. Elija la herramienta (de las sugerencias, o cualquier herramienta listada):

   ```powershell
   rv-hub launch rv-timeline --case-dir case
   ```

2. La aplicación de escritorio de la herramienta se abre con la carpeta del caso ya rellenada, y el hub imprime su id
   de proceso. Una herramienta no firmada por Rakvor (una compilación de desarrollo) se rechaza salvo que añada
   `--yes-untrusted`, que se registra antes. Use `--add-folder` para una copia portátil, `--lang` y `--actor` para los
   mensajes y el log de sesión.

**Qué escribe:** el log de sesión (`tool_launched` con la herramienta, la versión, el SHA-256 del ejecutable, la
firma, el caso y el pid). La herramienta escribe su propia ejecución en el caso.

**Cómo leer el resultado:** el código de salida 0 significa que la herramienta arrancó. El código de salida 1 significa
que no está instalada o no pudo arrancar; el código de salida 2, un nombre de herramienta desconocido o, para una
herramienta de análisis, una carpeta que no es un caso; el código de salida 3, una herramienta no firmada por Rakvor
sin `--yes-untrusted`, o un ejecutable que cambió desde que se listó. RV Triage (recolección) siempre se abre sin el
caso: se ejecuta en la máquina recolectada.

## Tarea 4: Verificar un caso

1. Ejecute `verify` sobre la carpeta del caso:

   ```powershell
   rv-hub verify --case-dir case --lang es --actor "Ana Ruiz" --no-timestamp
   ```

2. Lea el resumen. Sobre la misma copia, en un equipo donde están instalados RV HashInv y RV PDFAuth (así que se les
   puede preguntar; RV ImgAuth y RV RSMF no):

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

3. Para volver a leer la evidencia, añada `--rehash` (y `--evidence-dir` donde estén ahora las copias). Con una copia
   de `examples\sample\evidence` en `copies`, `rv-hub verify --case-dir case --rehash --evidence-dir copies --crosscheck off
   --no-timestamp` termina con `evidence re-hashed 5 (match 5, differ 0, missing 0)`.

**Qué escribe:** su propia ejecución dentro del caso, `<case>\runs\rv-hub\<RUN-ID>\` (logs e informes, un elemento por
registro del caso, ejecución y archivo de evidencia), y las entradas `run_started` y `run_finished` de la ejecución en
`case-log.jsonl`. Nada más cambia en el caso. Cuando el propio registro del caso no supera la verificación nunca se
extiende: la ejecución va a `--out`.

**Cómo leer el resultado:** el código de salida 0 significa ningún hallazgo de severidad alta: cada cadena, enlace,
sello de tiempo y salida registrada comprobados están íntegros. `CROSSCHECK_UNAVAILABLE` (info) significa que no se pudo
preguntar a la herramienta de una ejecución (no instalada aquí); una respuesta distinta de esa herramienta es el
hallazgo alto `TOOL_VERIFY_DISAGREES`. El código de salida 3 significa al menos un hallazgo alto (una ejecución rota,
una salida cambiada, evidencia que difiere del registro). Un caso íntegro muestra que la verificación no encontró
ninguna entrada editada, borrada o reordenada ni ninguna salida cambiada (truncar un log o reescribirlo entero solo se
detecta con un ancla externa: el registro del caso o un sello de tiempo); no prueba que un hallazgo sea correcto.

Opciones de verify:

| Opción | Qué fija |
| --- | --- |
| `--case-dir` | La carpeta del caso. Obligatoria. |
| `--rehash` | Volver a leer también cada archivo de evidencia registrado. |
| `--evidence-dir` | Dónde están ahora las copias de la evidencia (se buscan por nombre de archivo). |
| `--evidence` (`-E`) | Solo estos ids de evidencia (`E0001,E0002`). |
| `--crosscheck` | `auto` (por defecto: preguntar a la herramienta de cada ejecución) u `off`. |
| `--add-folder` | Buscar también en esta carpeta las herramientas a las que preguntar. |
| `--tool-exe` | Preguntar a este ejecutable por una herramienta (`rv-pdfauth=D:\portable\rv-pdfauth.exe`). |
| `--tsa-ca` | Paquete de CA al que debe encadenar el certificado de la TSA de cada token. |
| `--hash` (`-H`) | Uno o dos de md5, sha1, sha256, sha512, sha3-256, blake3 (por defecto sha256). |
| `--lang` (`-l`) | Idioma(s) de los informes: en, es, fr (separados por comas) o all. |
| `--actor` (`-a`) | Nombre del perito en el log de auditoría y en los informes. |
| `--case` (`-c`) | El id del caso: si se da, debe coincidir con `case.json`. |
| `--jurisdiction` (`-j`) | Se registra; la jurisdicción propia del caso fija el formato de custodia. |
| `--out` (`-o`) | Dónde va la ejecución solo cuando el registro del caso está roto (por defecto `rakvor-out`). |
| `--progress` (`-p`) | bar, jsonl o none. |
| `--tsa-url`, `--no-timestamp` | Autoridad RFC 3161 para el log propio de la ejecución, o ninguna solicitud (Tarea 6). |
| `--sign-cert`, `--sign-pass-env` | Firmar cada PDF con su certificado; la variable que contiene su contraseña. |

## Tarea 5: Verificar un log o una carpeta de caso

1. Compruebe el log de auditoría de una ejecución con `verify-log` (una ejecución de verificación de rv-hub, un log de
   sesión del hub, o la ejecución de cualquier herramienta Rakvor), o toda la carpeta del caso con `verify-case`:

   ```powershell
   rv-hub verify-log case\runs\rv-hub\20261201T171519Z-42cc3e\logs
   rv-hub verify-case case
   ```

2. Lea la salida (tras las dos verificaciones de la Tarea 4):

   ```text
   OK  32 entries, chain intact: case\runs\rv-hub\20261201T171519Z-42cc3e\logs\audit.jsonl
       truncation: the final entry #32 is anchored by the case log (run_finished)
       outputs: 60 verified of 60 recorded (sha256)
   OK  case SAMPLE-1: 14 case-log entries, 5 registered items, 6 runs verified: case
       outputs: 317 verified of 317 recorded by the runs' audit logs
       final case-log entry: #14 9f2c…
       note: a case whose logs were all rewritten, or cut at the end with their run folders, cannot be told from an original: compare the final hash with a copy kept elsewhere
   ```

3. Añada `--tsa-ca <TSA roots.pem>` a `verify-log` para comprobar también la cadena de certificados de la TSA, y
   `--rehash` a `verify-case` para volver a leer cada elemento registrado.

**Qué escribe:** nada. Ambos comandos solo leen.

**Cómo leer el resultado:** `OK` (código de salida 0) significa que ninguna entrada fue editada, borrada o
reordenada, que el log sigue llegando a la entrada que registró el registro del caso (la línea `truncation` dice qué entradas están ancladas), y que cada salida registrada conserva su hash.
`verify-case` es la misma comprobación que tienen todas las herramientas Rakvor; `verify` (Tarea 4) añade el informe,
los hallazgos por elemento y la verificación cruzada. También es un problema una carpeta de ejecución que el log del caso no anuncia, o una ejecución terminada
cuyo final falta allí. Los elementos registrados en una ruta de red se nombran, no se abren, salvo que añada
`--allow-network-paths`: esa ruta la escribió quien creó el caso. Añada
`--tsa-ca <archivo de CA>` para comprobar también quién emitió los sellos de tiempo; sin él, es una advertencia. `BROKEN` (código de salida 3) lista un problema por línea. El
código de salida 1 significa que el log o el archivo `--tsa-ca` no se puede leer (`verify-log`), o que la carpeta no es
una carpeta de caso (`verify-case`).

## Tarea 6: Añadir el sello de tiempo tras trabajar sin conexión

1. Sin conexión, verifique con `--no-timestamp` (o `RV_NO_TIMESTAMP=1`); sin esa opción, una ejecución sin conexión
   muestra `timestamp: pending`.
2. Cuando vuelva la red, selle la carpeta de logs de la ejecución:

   ```powershell
   rv-hub timestamp case\runs\rv-hub\20261201T171540Z-86228c\logs
   ```

3. Lea el resultado: `OK  timestamp 2026-12-01T17:15:51Z by http://timestamp.digicert.com covers entry #51`. Use
   `--tsa-url` para elegir otra autoridad, y `--actor` para nombrar al perito en la nueva entrada de auditoría.
4. Ejecute `verify-log` sobre la misma carpeta. Ahora muestra la línea del sello de tiempo y `TSA signature valid`:

   ```text
   OK  52 entries, chain intact: case\runs\rv-hub\20261201T171540Z-86228c\logs\audit.jsonl
       timestamp 2026-12-01T17:15:51Z by http://timestamp.digicert.com covers entry #51: TSA signature valid (signer: CN=DigiCert SHA256 RSA4096 Timestamp Responder 2026 1,O=DigiCert\, Inc.,C=US); chain not checked (pass --tsa-ca <CA bundle> to validate it)
       truncation: entries up to #51 are anchored by the case log (run_finished); 1 entry after it (timestamp_obtained) cannot be proven complete
       outputs: 126 verified of 127 recorded (sha256), 1 skipped
       not re-hashed: logs/timestamp-00051.tsr (RFC 3161 token: checked by the timestamp verification)
   ```

**Qué escribe:** `timestamp-<SEQ>.tsr` (el token RFC 3161) y `timestamp-<SEQ>.json` en la carpeta de logs, y la entrada
`timestamp_obtained` en `audit.jsonl`.

**Cómo leer el resultado:** el código de salida 0 significa que el sello de tiempo se obtuvo y se registró. El código
de salida 1 significa que no se pudo alcanzar la autoridad; no cambió nada, así que inténtelo más tarde. El código de
salida 3 significa que el log falta o está roto; no se añade ningún sello de tiempo a un log con la cadena rota. El sello de tiempo
prueba cuándo existía el log de verificación. Solo es cualificado según eIDAS si la dirección de la TSA es la de un
prestador cualificado de servicios de confianza (QTSP) incluido en una lista de confianza de la UE; la dirección por
defecto (DigiCert) no lo es (*to be verified*: por verificar con un abogado para cada presentación).

## Otros comandos

| Comando | Qué hace |
| --- | --- |
| `rv-hub self-test` | Comprueba cada algoritmo de hash contra valores de prueba publicados. |
| `rv-hub update-check` | Le dice si hay una versión más reciente de RV Hub publicada. Solo avisa: no se descarga nada. `RV_NO_UPDATE_CHECK=1` lo desactiva. |
| `rv-hub install TOOL` | Instala o actualiza una herramienta Rakvor (o `rv-hub install rv-hub`, el propio RV Hub) desde su última versión: el SHA-256 del instalador debe coincidir con `SHA256SUMS` y su firma debe encadenar con la raíz de Rakvor; luego se abre para que usted lo siga. `--download-only` se detiene tras las comprobaciones e imprime la ruta del instalador. Cada paso queda en el log de sesión; `RV_NO_UPDATE_CHECK=1` lo desactiva. |
| `rv-hub describe --json` | Imprime la descripción propia de RV Hub (esquema `rakvor.describe/1`). No lee ni escribe nada. |

## Códigos de salida

| Código | Significado | Lo devuelve |
| --- | --- | --- |
| 0 | `tools`: ninguna firma incorrecta; `case`: resumen impreso; `launch`: la herramienta arrancó; `verify`: ningún hallazgo de severidad alta; los comandos de logs: todo lo comprobado está íntegro. | todos los comandos |
| 1 | Error de ejecución: el log de sesión no se puede escribir, una herramienta no instalada o que no pudo arrancar (`launch`), registro del caso bloqueado, salida no escribible, un `--tsa-ca` o certificado de firma ilegible, TSA inalcanzable (solo `timestamp`), no es una carpeta de caso (`case`, `verify-case`), un autotest fallido, o una comprobación de versión que no se pudo hacer. Para `install`: desactivado, una descarga fallida, o el instalador cancelado o fallido. | todos los comandos salvo `describe` |
| 2 | Error de uso: opción desconocida o valor erróneo, nombre de herramienta desconocido o carpeta que no es un caso (`launch`), una carpeta que no existe (`case`), una carpeta que no es una carpeta de caso o `--case` de otro caso (`verify`). Para `install`: una herramienta que RV Hub no instala. | todos los comandos |
| 3 | `tools`: un ejecutable firmado bajo otra raíz o con una firma que no se verifica; `launch`: rechazado (no firmado por Rakvor sin `--yes-untrusted`, o cambiado desde que se listó); `verify`: al menos un hallazgo de severidad alta; un log roto, una comprobación del caso fallida, o (para `update-check`) una versión más reciente. Para `install`: el instalador rechazado (SHA-256 distinto del de `SHA256SUMS`, o no firmado bajo la raíz de Rakvor). | `tools`, `launch`, `verify`, `verify-log`, `verify-case`, `timestamp`, `update-check`, `install` |
| 130 | Cancelado con Ctrl+C: la cancelación está en el log de auditoría. | `verify` |

## Dónde van las salidas

```mermaid
flowchart TB
    D["%LOCALAPPDATA%\Rakvor\RV Hub (or RV_HUB_DATA_DIR)"] --> S["logs/SESSION-ID/<br/>audit.jsonl · audit.log · environment.json"]
    D --> ST["settings.json<br/>added folders · recent cases · interface language"]
    C["--case-dir CASE"] --> RUN["runs/rv-hub/&lt;RUN-ID&gt;/"]
    RUN --> L["logs/<br/>audit.jsonl · audit.log · hashes.csv · environment.json · timestamp-SEQ.tsr/.json"]
    RUN --> R["reports/<br/>statistics.json/.LANG.html/.LANG.pdf · items/NNNNN-name/"]
    C --> CJ["case-log.jsonl<br/>run_started · run_finished"]
```

`tools` y `launch` solo escriben el log de sesión del hub; `case` no escribe nada. `verify` escribe su ejecución dentro de la carpeta
del caso, en `<CASE>/runs/rv-hub/<RUN-ID>/`, y solo recurre a `--out` cuando el propio registro del caso está roto.
Conserve la carpeta del caso completa: la carpeta de logs de cada ejecución deja constancia de lo que se comprobó.
