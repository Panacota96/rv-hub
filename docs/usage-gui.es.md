> La versión de referencia es la inglesa ([usage-gui.md](usage-gui.md)); esta traducción la sigue.

# Usar la aplicación de escritorio (Windows 10/11)

Inicie **RV Hub** desde el menú Inicio ("Rakvor") o haga doble clic en `rv-hub-gui.exe` (zip portable). La aplicación
también funciona en máquinas virtuales sin controlador gráfico (renderizado por software).
`rv-hub-gui.exe --case-dir E:\CASE-014`, o una carpeta de caso soltada sobre el icono, abre ese caso al iniciar.

Una ventana, tres pestañas: **Herramientas** (qué herramientas Rakvor están instaladas y son de confianza), **Caso**
(qué se ha hecho y qué falta) y **Verificar** (verificación del caso completo). El idioma de la interfaz (English,
Español, Français) se elige arriba a la derecha y cambia todas las etiquetas a la vez; es independiente del idioma de
los informes. Qué hace cada botón y qué escribe, tarea por tarea: [quick-guide.es.md](quick-guide.es.md).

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

## Cómo usar (ayuda en la aplicación)

Cada pestaña tiene un botón **Cómo usar** en la barra superior, junto a los botones de las pestañas. Abre un panel
sobre la ventana con la ayuda de la pestaña actual: para qué sirve, los pasos en orden, una tabla de cada campo y
botón (su etiqueta tal como se ve, qué significa, si es obligatorio y, si es opcional, su valor por defecto, qué
escribir, qué lo hace no válido), qué escribe la pestaña y dónde, y la ruta de la guía completa en la carpeta de
instalación (`docs\quick-guide.es.md`, en el idioma de la interfaz). La lista de pantallas arriba del panel cambia a la
ayuda de otra pestaña. **Cerrar** o Escape lo cierra. En el propio formulario, los campos obligatorios terminan en
` *`, y al pasar el ratón sobre un campo se ve el mismo significado. Abrir, cambiar y cerrar el panel queda en el
registro de la sesión (`ui_help_opened`, `ui_help_screen_selected`, `ui_help_guide_opened`, `ui_help_closed`). El
mismo texto, generado desde los mismos datos, está en [quick-guide.es.md](quick-guide.es.md) ("Ayuda en la aplicación").

Por cada solicitud, `ui_help_guide_opened` registra la ruta y un resultado (`result`). Si falla la comprobación
de la ruta, `refused` indica que no se inició ningún proceso. Si no se pudo iniciar el visor, `launch_failed`
incluye el error del sistema en `error` y el panel muestra un mensaje. El mensaje desaparece si el siguiente
intento tiene éxito. `launch_requested` indica que el sistema aceptó la solicitud. No confirma que se haya mostrado la guía.

```mermaid
flowchart LR
    B["Cómo usar<br/>(barra superior, cada pestaña)"] --> P["Panel de ayuda<br/>pestaña actual"]
    P --> S["para qué sirve · pasos"]
    P --> F["tabla de campos<br/>etiqueta · significado · obligatorio/defecto · qué escribir · no válido si"]
    P --> O["salidas<br/>runs/rv-hub/RUN-ID · registro de la sesión"]
    P --> G["docs\quick-guide*.md<br/>en la carpeta de instalación"]
    D[("i18n/LANG.json<br/>sección help")] --> P
    D --> Q["tablas de la guía rápida<br/>(generadas, probadas)"]
    D --> T["texto al pasar el ratón y * en<br/>los campos obligatorios"]
```

## Herramientas

![Pestaña Herramientas](images/hub-tools.png)

Una ficha por herramienta encontrada en los programas instalados, `%LOCALAPPDATA%\Programs\Rakvor`, el `PATH` y las
carpetas que añada. Una herramienta conocida (rv-triage, rv-hashinv, rv-pdfauth, rv-imgauth, rv-rsmf, rv-certcheck,
rv-mailauth, rv-avauth, rv-timeline, rv-report) que no se encuentra aparece atenuada como *no instalada*. La ficha de
RV Triage lleva la etiqueta *recolección — se ejecuta en el equipo investigado*: su botón Abrir la inicia sin
argumentos, nunca sobre el caso abierto (se ejecuta en la máquina recolectada, desde un soporte extraíble; registre su
paquete con RV HashInv). Cada ficha muestra la versión, dónde se encontró, la ruta de instalación y el distintivo de
firma del ejecutable de la GUI:

| Distintivo | Significado | Apertura |
| --- | --- | --- |
| verde **Firmado por Rakvor** | firma Authenticode válida que encadena a la raíz de Rakvor | arranca en el acto |
| ámbar **Sin firma** | sin firma (p. ej. una compilación de desarrollo) | pregunta antes, indicando el riesgo |
| rojo **Firmado por otra raíz** | firmado, pero no publicado por Rakvor | pregunta antes, indicando el riesgo |
| rojo **Firma no válida** | modificado después de firmarse, o dañado | pregunta antes, indicando el riesgo |
| gris **Firma no comprobada** | no es Windows, o el archivo no se pudo comprobar | pregunta antes, indicando el riesgo |

**Abrir** abre la herramienta sobre el caso abierto (`--case-dir`). Sin ningún caso abierto, la abre sin caso,
después de preguntar. RV Triage (recolección) siempre se abre sin argumentos, aunque haya un caso abierto. El
ejecutable se vuelve a calcular y su firma se vuelve a comprobar al abrirlo; si cambió desde que se hizo la lista, se
le vuelve a preguntar o se rechaza la apertura (actualice la lista).

**Carpetas portátiles**: un campo de texto, *Examinar…* (Windows) y **Añadir** añaden p. ej. una versión descomprimida
en una memoria USB, **Quitar** retira una; **Actualizar** vuelve a buscar. Las carpetas añadidas se recuerdan.
**Buscar versiones nuevas (todas las herramientas Rakvor)** pregunta a github.com por la última versión de cada
herramienta; la comprobación misma no descarga nada (los botones de instalar y actualizar de abajo solo descargan al
hacer clic).

**Instalar la última** (una herramienta no instalada) y **Actualizar a X.Y.Z** (se encontró una versión más reciente)
abren primero un diálogo de confirmación: el título y el id de la herramienta, la versión a instalar (y la
instalada en una actualización), la página de la versión y lo que pasará (descargar `setup.exe` y `SHA256SUMS` de
github.com, comprobar el SHA-256 y la firma de Rakvor, y luego abrir el instalador normal, donde usted acepta la
licencia), y lo que un resultado correcto no prueba (`SHA256SUMS` viene de la misma versión, así que una cuenta
de GitHub o una clave de firma comprometidas pasan las dos comprobaciones; la firma no dice qué herramienta ni qué
versión; la revocación no se comprueba). **Instalar** continúa (se registra antes de descargar nada; si no se
puede registrar, no se inicia nada), **Cancelar** o Escape lo detiene (también se registra); la lista se actualiza al terminar el instalador. **Actualizar RV Hub**, junto a la línea de
versión nueva arriba, pregunta igual y luego cierra el hub para que el instalador pueda reemplazarlo. En una
tarjeta atenuada *no instalada* el control de instalación conserva toda su intensidad: **Instalar la última**;
desactivado con *Comprobando la última versión…* mientras la comprobación sigue; el motivo y **Reintentar** si la
comprobación falló; o una nota de que la instalación desde el hub está desactivada (marque *Buscar versiones
nuevas* para volver a activarla). Las comprobaciones están en [usage.es.md](usage.es.md) (2.7).

Mientras se hace la lista de herramientas (al arrancar) o se actualiza (tras una instalación, **Actualizar** o una
carpeta añadida), ninguna tarjeta ofrece instalar ni actualizar: una tarjeta que aún no se sabe si está instalada
dice *Buscando herramientas instaladas…*, y el botón **Instalar** del diálogo espera a que la lista se conozca. Una
instalación de la versión ya instalada (o de una anterior) se rechaza y se registra (`install_not_needed`), como
hace `rv-hub install`. Cuando una versión aparece antes de que se suban sus archivos (`SHA256SUMS` o `setup.exe`
responden HTTP 404), el aviso dice que los archivos de la versión aún no están publicados: vuelva a intentarlo en
unos minutos.

Los mensajes (una herramienta iniciada, una instalación terminada, un error) aparecen en un aviso bajo las
pestañas. Un aviso largo se ajusta al ancho de la ventana; **Cerrar**, a su lado, lo cierra.

## Caso

![Pestaña Caso](images/hub-case.png)

- **Abrir** una carpeta de caso (la carpeta con `case.json`): escríbala o péguela, use *Examinar…*, elija uno de los
  casos **Recientes**, o suelte la carpeta sobre la ventana (en cualquier pestaña).
- **Crear caso** inicia rv-hashinv sobre una carpeta vacía (o nueva): la herramienta de ingreso crea `case.json`. RV Hub
  nunca escribe `case.json` por sí mismo.
- La cabecera muestra el id del caso, la jurisdicción (formato de custodia) y una comprobación rápida de la cadena del
  registro del caso.
- **Evidencia**: id, archivo, tamaño y las herramientas cuyas ejecuciones examinaron cada elemento. Un caso sin
  evidencia todavía añade "¿Recolectado con RV Triage? Registre la carpeta de su paquete con RV HashInv."
- **Ejecuciones**: herramienta, id de ejecución, hora (UTC), hallazgos Alto / Medio / Bajo / Info, sello de tiempo
  (obtenido, pendiente, desactivado) y estado. Una ejecución en la que una verificación de esta sesión encontró un
  problema lo indica aquí hasta que la misma comprobación no encuentre ninguno.
- **Hallazgos por severidad** sobre todas las ejecuciones, y cualquier **problema** al leer la carpeta. Un registro del caso
  roto aparece primero, en rojo.
- **Copias de la evidencia en** (opcional): la carpeta donde está ahora la evidencia, cuando ya no está en su ruta
  registrada. Las sugerencias que dependen del contenido de un archivo (un `.txt` que es una exportación de WhatsApp,
  un archivo cuyo contenido es un PDF, una imagen o un correo, un `.msg` de Outlook cuya clase de mensaje dice correo
  o Teams) lo buscan allí por nombre de archivo, como hace `rv-hub case --evidence-dir`. Es el mismo valor que la
  carpeta de recálculo de la pestaña Verificar; una carpeta que no existe se rechaza.
- **Pasos siguientes sugeridos**, cada uno con su motivo y un botón que abre con un clic la herramienta sugerida sobre
  el caso. RV Timeline se sugiere cuando hay ejecuciones completas de dos o más herramientas y el caso no tiene una
  línea de tiempo más reciente que ellas (en la captura no está instalada, así que la línea lo dice en lugar de ofrecer
  el botón). Cuando el registro del caso está roto, ir a **Verificar** es el primer paso. Para un sello de tiempo
  pendiente, cada ejecución muestra el comando que se debe ejecutar con conexión
  (`<herramienta> timestamp "<ejecución>\logs"`) con un botón **Copiar comando**.

La vista es de solo lectura: no se cambia nada en la carpeta del caso. Se vuelve a leer con **Actualizar** y cada vez
que la ventana recupera el foco (por ejemplo tras cerrar una herramienta que añadió una ejecución).

## Verificar

Las opciones de `rv-hub verify`: la carpeta del caso (sigue al caso abierto), *recalcular el hash de la evidencia
registrada* (con una carpeta opcional donde están ahora las copias, compartida con la pestaña Caso), la verificación
cruzada (pedir a la herramienta instalada y firmada por Rakvor de cada ejecución que verifique también sus logs), el
**CA de la TSA** (`--tsa-ca`: raíces PEM o DER; con él, el token de sello de tiempo de cada ejecución también se
comprueba para una cadena de certificados de la TSA hasta esas raíces en el genTime del token; sin él se comprueba la
firma de la TSA y la cadena se indica como no comprobada; un paquete ilegible se rechaza antes de que empiece la
ejecución), 1 o 2 algoritmos de hash, el idioma de los informes, el perito y el id del caso, y la sección de confianza
(sello de tiempo confiable, certificado de firma de PDF y contraseña —solo en memoria— y el formato de custodia).
La ruta del certificado de firma se aplica (y se registra una vez) al salir del campo o pulsar Intro, así que una
ruta con espacios se puede escribir tal cual.

**Iniciar verificación** muestra el progreso, el tiempo transcurrido (siempre en movimiento), el tiempo restante
estimado y **Cancelar**. Cerrar la ventana durante una verificación también solicita su cancelación. La ventana
sigue abierta hasta completar los informes parciales y el registro de auditoría (una solicitud de sello de tiempo
pendiente puede tardar hasta 15 segundos, y un archivo en un almacenamiento que no responde, más). Si la propia
verificación falla o no se puede completar el registro del caso, se muestra el error y hay que cerrar la ventana otra vez.
La cancelación no interrumpe la comprobación cruzada. Se espera hasta 120 segundos a que termine el comando
`verify-log` de la herramienta actual. Si una instalación
aún se está comprobando al empezar el cierre, se detiene antes de abrir su instalador.
La tabla de resultados tiene una fila por elemento —el registro del caso, cada ejecución, cada
archivo de evidencia recalculado— con su resultado (ok, atención, problema) y sus hallazgos por nombre (el código
está en la ayuda emergente). Encima, una línea indica el peor resultado y nombra los elementos que lo tienen, seguida de
los hallazgos por severidad, el estado del sello de tiempo y la carpeta de los resultados. Una línea verde significa
que estas comprobaciones no encontraron problemas, no que el caso sea auténtico. La línea es ámbar
cuando no se revisaron todos los elementos o alguna comprobación no se pudo hacer, y las líneas siguientes dicen qué no
se comprobó. La pestaña Caso sigue nombrando los elementos con un problema hasta que se verifiquen sin él, mientras la
aplicación esté abierta. **Abrir informe** abre la página de
estadísticas en el idioma de los informes; **Abrir carpeta de la ejecución** abre esa carpeta:
`<case>/runs/rv-hub/<RUN-ID>`, o la carpeta de salida cuando el registro del caso está roto, porque nunca se escribe en
un caso roto.

## Qué registra la aplicación

Cada acción se escribe, con su hora (`at_utc`), en el log de sesión del hub
(`%LOCALAPPDATA%\Rakvor\RV Hub\logs\<SESSION-ID>\audit.jsonl`, una cadena de hashes). Las opciones de Verificar van
también al log de auditoría de la propia ejecución de verificación, como en todas las herramientas Rakvor.

| Acción | Se registra como |
| --- | --- |
| Cambiar de pestaña / de idioma de la interfaz | `ui_tab_selected`, `ui_interface_language_changed` |
| Actualizar las herramientas, añadir / quitar una carpeta | `ui_tools_refreshed`, `ui_tools_listed`, `ui_folder_added`, `ui_folder_removed`; `discovery_failed` si la búsqueda de herramientas se detiene sin resultado |
| Abrir | `ui_launch_clicked`, luego el `tool_launched` del núcleo (herramienta, versión, SHA-256 del exe, firma, caso, pid) |
| Confirmar una herramienta no fiable | `ui_launch_untrusted_confirmed`, luego el `tool_untrusted_confirmed` del núcleo |
| Confirmar una apertura sin caso / cancelar el diálogo | `ui_launch_without_case_confirmed`, `ui_launch_cancelled` |
| Abrir / actualizar / cerrar un caso, crear un caso | `ui_case_opened`, `ui_case_refreshed`, `ui_case_closed`, `ui_create_case_clicked` |
| Fijar la carpeta de evidencia en la pestaña Caso | `ui_case_evidence_dir_changed` (y `ui_evidence_dir_changed` en la siguiente ejecución de verificación) |
| Cambiar una opción de Verificar | `ui_rehash_changed`, `ui_crosscheck_changed`, `ui_tsa_ca_changed`, `ui_hash_selection_changed`, … |
| Iniciar / cancelar una verificación | `ui_verify_started` (+ `ui_start_clicked` en la ejecución), `ui_cancel_clicked`; `verify_interrupted` si la verificación se detiene sin resultado |
| Cerrar la ventana durante una verificación | `ui_window_close_requested` una sola vez en el registro de sesión. En la ejecución, `run_cancelled` si se detecta la cancelación al procesar los elementos, y después `run_finished` |
| Abrir el informe / la carpeta de la ejecución | `ui_report_opened`, `ui_run_folder_opened` |
| Instalar o actualizar una herramienta, actualizar el hub | `ui_install_clicked` (se abre el diálogo), `ui_install_confirmed` o `ui_install_cancelled`, `ui_release_check_retried` (**Reintentar**), luego los pasos `install_*` del núcleo (URL, tamaño, SHA-256, coincidencia de la suma, firma, pid, código de salida, limpieza); `install_handed_over`, `hub_closing_for_update`; `install_left_running` cuando la ventana se cierra durante el instalador de una herramienta; `install_interrupted` cuando se desconoce el resultado de una instalación |

## Ajustes

Las carpetas añadidas, los casos recientes y el idioma de la interfaz se guardan en `settings.json` en la carpeta de
datos del hub (`%LOCALAPPDATA%\Rakvor\RV Hub`; se cambia con `RV_HUB_DATA_DIR`). Cuando esa carpeta no se puede
escribir, se usa en su lugar una carpeta del directorio temporal y la ventana lo dice; cuando ninguna se puede
escribir, los ajustes duran solo la sesión. Cuando no se puede crear ningún log de sesión, la apertura de herramientas
se desactiva (debe quedar auditada).

## Mismos resultados que la línea de comandos

La pestaña Verificar llama al mismo motor que `rv-hub verify`; `environment.json` registra `"frontend": "gui"`.
