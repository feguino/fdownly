/**
 * La documentación en español. Las claves son el texto en inglés de las
 * páginas (src/components/pages/docs); ver index.tsx. Usa «tú».
 */
export const es = {
  "Introduction":
    "Introducción",
  "What is FDownly?":
    "¿Qué es FDownly?",
  "FDownly is a free, open-source download manager built from scratch in Rust. It splits files into parallel segments, persists progress in SQLite, and runs on every major platform — with a desktop app, CLI tool, and browser extension.":
    "FDownly es un gestor de descargas gratuito y de código abierto, creado desde cero en Rust. Divide los archivos en segmentos paralelos, guarda el progreso en SQLite y funciona en las principales plataformas, con app de escritorio, línea de comandos y extensión del navegador.",
  "Why FDownly?":
    "¿Por qué FDownly?",
  "IDM costs $25+, only works on Windows, and looks like it hasn't been updated since 2005. Free Download Manager is bloated with ads. Most alternatives lack cross-platform support. FDownly solves all of that.":
    "IDM cuesta más de 25 $, solo funciona en Windows y parece no haberse actualizado desde 2005. Free Download Manager está cargado de anuncios. La mayoría de las alternativas no son multiplataforma. FDownly resuelve todo eso.",
  "Feature":
    "Función",
  "Free & Open Source":
    "Gratuito y de código abierto",
  "Cross-platform":
    "Multiplataforma",
  "Multi-segment downloads":
    "Descargas multisegmento",
  "Crash-safe resume":
    "Reanudación a prueba de fallos",
  "CLI tool":
    "Línea de comandos",
  "Queue scheduling":
    "Programación de colas",
  "Per-download speed limits":
    "Límite de velocidad por descarga",
  "Browser extension":
    "Extensión del navegador",
  "Modern UI":
    "Interfaz moderna",
  "MIT License":
    "Licencia MIT",
  "Architecture at a Glance":
    "La arquitectura de un vistazo",
  "FDownly is a monorepo with a shared Rust core. The same download engine powers both the desktop app and the CLI — feature parity is guaranteed.":
    "FDownly es un monorepositorio con un núcleo común en Rust. El mismo motor de descarga impulsa la app de escritorio y la línea de comandos, así que ambas ofrecen las mismas funciones.",
  "Rust download engine — segments, queues, rate limiting, persistence":
    "Motor de descarga en Rust: segmentos, colas, límite de velocidad y persistencia",
  "Single source of truth for downloads, segments, and settings":
    "Única fuente de verdad para descargas, segmentos y ajustes",
  "Crash-safe":
    "A prueba de fallos",
  "Progress saved atomically after every chunk. Resume after power failures.":
    "El progreso se guarda de forma atómica después de cada bloque. Continúa tras un corte de luz.",
  "Runs Everywhere":
    "Funciona en todas partes",
  "Key Features":
    "Funciones principales",
  "License":
    "Licencia",
  "Use, modify, and distribute FDownly freely. No restrictions, no telemetry, no ads.":
    "Usa, modifica y distribuye FDownly libremente. Sin restricciones, sin telemetría y sin anuncios.",
  "Getting Started →":
    "Primeros pasos →",
  "Install and start downloading":
    "Instala FDownly y empieza a descargar",
  "Core Engine →":
    "Motor de descarga →",
  "How multi-segment downloads work":
    "Cómo funcionan las descargas multisegmento",
  "Why FDownly exists, what makes it different, and how it compares to alternatives like IDM.":
    "Por qué existe FDownly, qué lo hace diferente y cómo se compara con alternativas como IDM.",
  "Getting Started":
    "Primeros pasos",
  "FDownly is a free, open-source download manager built with Rust. This guide covers installation and basic usage.":
    "FDownly es un gestor de descargas gratuito y de código abierto hecho con Rust. Esta guía explica la instalación y el uso básico.",
  "Install the Desktop App":
    "Instala la app de escritorio",
  "Download the latest release for your operating system from the [download page](/download) or [GitHub Releases](https://github.com/feguino/fdownly/releases/latest).":
    "Descarga la última versión para tu sistema operativo desde la [página de descarga](/download) o desde [GitHub Releases](https://github.com/feguino/fdownly/releases/latest).",
  "Installation":
    "Instalación",
  "New installs save files in Downloads by default. In List view, click a row to select it. Click the arrow on the right to show or hide details.":
    "En las instalaciones nuevas, los archivos se guardan en Descargas de forma predeterminada. En la vista de lista, haz clic en una fila para seleccionarla. Haz clic en la flecha de la derecha para mostrar u ocultar los detalles.",
  "FDownly 1.14.0 · December 22, 2026":
    "FDownly 1.14.0 · 22 de diciembre de 2026",
  "Choose **+ Add** and paste a file link. Use **Reorder** to move downloads in a manually sorted queue.":
    "Elige **+ Añadir** y pega el enlace de un archivo. Usa **Orden** para mover las descargas de una cola ordenada manualmente.",
  "Select a download in Detailed view and pin the right panel to keep its details and activity visible. Drag the divider to resize it.":
    "Selecciona una descarga en la vista detallada y fija el panel derecho para tener siempre a la vista sus detalles y su actividad. Arrastra el separador para cambiar el tamaño.",
  "Search Settings for a preference. Under Downloads, you can pause transfers on metered networks.":
    "Busca una opción en Configuración. En Descargas puedes pausar las transferencias en redes de uso medido.",
  "Removed an entry by mistake? Choose **Undo** within 10 seconds. Deleted files cannot be restored this way.":
    "¿Has quitado una entrada por error? Elige **Deshacer** en los 10 segundos siguientes. Los archivos eliminados no se pueden recuperar así.",
  "Connect Your Browser":
    "Conecta tu navegador",
  "Version 1.14.0 includes the extension. Open **Settings → Browser Integration** and follow the [browser setup guide](/docs/extension) to load and pair it.":
    "La versión 1.14.0 incluye la extensión. Abre **Configuración → Integración con el navegador** y sigue la [guía de configuración del navegador](/docs/extension) para cargarla y vincularla.",
  "Install the CLI":
    "Instala la línea de comandos",
  "The CLI shares the same core engine as the desktop app. Install it from source:":
    "La línea de comandos usa el mismo motor que la app de escritorio. Instálala desde el código fuente:",
  "Terminal":
    "Terminal",
  "Quick Start":
    "Inicio rápido",
  "Start a download from the command line:":
    "Inicia una descarga desde la línea de comandos:",
  "Next Steps":
    "Siguientes pasos",
  "CLI Reference →":
    "Referencia de la línea de comandos →",
  "Commands, options, and automation":
    "Comandos, opciones y automatización",
  "Browser Extension →":
    "Extensión del navegador →",
  "Capture downloads from your browser":
    "Captura descargas desde tu navegador",
  "Install FDownly and start downloading — getting started guide.":
    "Instala FDownly y empieza a descargar: guía de primeros pasos.",
  "CLI Reference":
    "Referencia de la línea de comandos",
  "The `fdownly` CLI provides full command-line access to FDownly's download engine. It shares the same core library (`fdownly-core`) as the desktop app.":
    "El comando `fdownly` da acceso completo al motor de descarga de FDownly desde la terminal. Usa la misma biblioteca (`fdownly-core`) que la app de escritorio.",
  "Install":
    "Instalar",
  "Basic Usage":
    "Uso básico",
  "Advanced Usage":
    "Uso avanzado",
  "Queue management, batch imports, and URL probing:":
    "Gestión de colas, importación por lotes y análisis de enlaces:",
  "Download Management":
    "Gestión de descargas",
  "`fdownly add <URL>` — Add a new download":
    "`fdownly add <URL>` — Añade una descarga",
  "`fdownly list` — List all downloads":
    "`fdownly list` — Muestra todas las descargas",
  "`fdownly info <ID>` — Show download details":
    "`fdownly info <ID>` — Muestra los detalles de una descarga",
  "`fdownly pause <ID>` — Pause a download":
    "`fdownly pause <ID>` — Pausa una descarga",
  "`fdownly resume <ID>` — Resume a download":
    "`fdownly resume <ID>` — Reanuda una descarga",
  "`fdownly cancel <ID>` — Cancel a download":
    "`fdownly cancel <ID>` — Cancela una descarga",
  "`fdownly delete <ID>` — Delete a download":
    "`fdownly delete <ID>` — Elimina una descarga",
  "Options":
    "Opciones",
  "`-o, --output <PATH>` — Save location":
    "`-o, --output <PATH>` — Carpeta de destino",
  "`-q, --queue <QUEUE_ID>` — Add to specific queue":
    "`-q, --queue <QUEUE_ID>` — Añade la descarga a una cola concreta",
  "`-s, --segments <N>` — Number of parallel segments":
    "`-s, --segments <N>` — Número de segmentos paralelos",
  "`-n, --now` — Start immediately":
    "`-n, --now` — Empieza de inmediato",
  "`--with-file` — Delete downloaded file when deleting":
    "`--with-file` — Al eliminar una descarga, borra también el archivo",
  "Queue Commands":
    "Comandos de colas",
  "`fdownly queue list` — List all queues":
    "`fdownly queue list` — Muestra todas las colas",
  "`fdownly queue create <NAME>` — Create a queue":
    "`fdownly queue create <NAME>` — Crea una cola",
  "`fdownly queue delete <ID>` — Delete a queue":
    "`fdownly queue delete <ID>` — Elimina una cola",
  "`fdownly queue start <ID>` — Start a queue":
    "`fdownly queue start <ID>` — Inicia una cola",
  "`fdownly queue stop <ID>` — Stop a queue":
    "`fdownly queue stop <ID>` — Detiene una cola",
  "Next: Browser Extension →":
    "Siguiente: Extensión del navegador →",
  "CLI Documentation":
    "Documentación de la línea de comandos",
  "FDownly CLI — full command-line reference for automation and scripting.":
    "Línea de comandos de FDownly: referencia completa para automatización y scripts.",
  "Auto-Intercept":
    "Captura automática",
  "Automatically intercepts browser downloads and sends them to FDownly for accelerated downloading.":
    "Intercepta automáticamente las descargas del navegador y las envía a FDownly para acelerarlas.",
  "Context Menu":
    "Menú contextual",
  "Right-click any link to download with FDownly. Works on files, images, and media.":
    "Haz clic derecho en cualquier enlace para descargarlo con FDownly. Funciona con archivos, imágenes y contenido multimedia.",
  "Batch Downloads":
    "Descargas por lotes",
  "Download all links on a page at once. Filters by file type and pattern.":
    "Descarga a la vez todos los enlaces de una página. Filtra por tipo de archivo y patrón.",
  "Per-Site Settings":
    "Ajustes por sitio",
  "Disable FDownly on specific websites. Your rules are synced across browser sessions.":
    "Desactiva FDownly en sitios concretos. Tus reglas se sincronizan entre sesiones del navegador.",
  "Cookie-Based Auth":
    "Autenticación con cookies",
  "Passes the cookies for a link to FDownly, so downloads work on sites where you are signed in.":
    "Pasa a FDownly las cookies del enlace, para que las descargas funcionen en los sitios donde has iniciado sesión.",
  "Real-time Status":
    "Estado en tiempo real",
  "Shows connection status and active downloads in the popup. Visual feedback for every action.":
    "Muestra el estado de la conexión y las descargas activas en la ventana emergente. Cada acción tiene respuesta visual.",
  "Background Script":
    "Script en segundo plano",
  "Manages extension lifecycle, handles download interception, communicates with the desktop app, and sets up context menus.":
    "Gestiona el ciclo de vida de la extensión, intercepta las descargas, se comunica con la app de escritorio y configura los menús contextuales.",
  "Content Script":
    "Script de contenido",
  "Runs on web pages. Detects downloadable links, handles deep link opening for dialogs, and collects page information.":
    "Se ejecuta en las páginas web. Detecta enlaces descargables, abre enlaces profundos para los cuadros de diálogo y recopila información de la página.",
  "Popup UI":
    "Ventana emergente",
  "Shows extension status, displays active downloads, and allows quick configuration without leaving the page.":
    "Muestra el estado de la extensión y las descargas activas, y permite hacer ajustes rápidos sin salir de la página.",
  "API Client":
    "Cliente de la API",
  "WebSocket and HTTP client for desktop app communication. Handles request/response matching and connection lifecycle.":
    "Cliente WebSocket y HTTP para comunicarse con la app de escritorio. Empareja solicitudes y respuestas y gestiona la conexión.",
  "Browser Extension":
    "Extensión del navegador",
  "Seamless integration between your web browser and FDownly desktop app. Capture downloads from Chrome, Firefox, and Edge.":
    "Integra tu navegador con la app de escritorio de FDownly. Captura descargas de Chrome, Firefox y Edge.",
  "& Brave":
    "y Brave",
  "Temporary add-on":
    "Complemento temporal",
  "Features":
    "Funciones",
  "Set Up the Bundled Extension":
    "Configura la extensión incluida",
  "Choose your browser at the first start, or later in **Settings → Browser Integration**. FDownly starts it and shows the address and folder to paste. The extension then pairs by itself in Chrome, Edge, Brave and Firefox. With a portable copy or the Microsoft Store version, keep the app running and load the extension within five minutes to pair automatically.":
    "Elige tu navegador en el primer inicio o más tarde en **Configuración → Integración con el navegador**. FDownly lo abre y muestra la dirección y la carpeta que debes pegar. Después, la extensión se vincula sola en Chrome, Edge, Brave y Firefox. Con una copia portable o la versión de Microsoft Store, deja la app abierta y carga la extensión en menos de cinco minutos para que se vincule automáticamente.",
  "Chrome, Edge and Brave":
    "Chrome, Edge y Brave",
  "Open `chrome://extensions`, `edge://extensions` or `brave://extensions`. Enable Developer mode, choose **Load unpacked** and select the `chrome-mv3` folder.":
    "Abre `chrome://extensions`, `edge://extensions` o `brave://extensions`. Activa el modo de desarrollador, elige **Cargar descomprimida** (Load unpacked) y selecciona la carpeta `chrome-mv3`.",
  "Firefox 109 or later":
    "Firefox 109 o posterior",
  "Open `about:debugging#/runtime/this-firefox`, choose **Load Temporary Add-on** and select `firefox-mv2/manifest.json`. Firefox removes temporary extensions on restart.":
    "Abre `about:debugging#/runtime/this-firefox`, elige **Cargar complemento temporal** (Load Temporary Add-on) y selecciona `firefox-mv2/manifest.json`. Firefox quita las extensiones temporales al reiniciarse.",
  "Manual Setup":
    "Configuración manual",
  "For a separate install, extract the matching ZIP from [GitHub Releases](https://github.com/feguino/fdownly/releases) and load it as described above. If the extension shows PAIR, choose **Pair automatically** in the extension options. If that fails, choose **Pair browser** in Browser Integration and enter the code in the extension options. Use a fresh code for each browser.":
    "Para instalarla por separado, extrae el ZIP correspondiente de [GitHub Releases](https://github.com/feguino/fdownly/releases) y cárgalo como se indica arriba. Si la extensión muestra PAIR, elige **Vincular automáticamente** en las opciones de la extensión. Si no funciona, elige **Vincular navegador** en Integración con el navegador e introduce el código en las opciones de la extensión. Usa un código nuevo para cada navegador.",
  "PDFs and Expired Links":
    "PDF y enlaces caducados",
  "In 1.13.0, PDF viewer saves, including those from Adobe Acrobat, stay in the browser when the viewer cannot provide a direct file link.":
    "En la versión 1.13.0, los PDF que guardas desde un visor, incluido el de Adobe Acrobat, se quedan en el navegador si el visor no puede dar un enlace directo al archivo.",
  "If a signed HTTPS link expires, refresh the original page and leave its tab active. Right-click the failed download in FDownly to renew the link. The extension needs a single matching link on a page with the same origin.":
    "Si caduca un enlace HTTPS firmado, recarga la página original y deja activa su pestaña. Haz clic derecho en la descarga fallida en FDownly para renovar el enlace. La extensión necesita que haya un único enlace coincidente en una página del mismo origen.",
  "Files Behind a Sign-in":
    "Archivos que requieren iniciar sesión",
  "Sites such as SharePoint and OneDrive give files only to signed-in users. In versions after 1.13.0, FDownly checks the link with your browser's cookies. If the site still sends a web page instead of the file, the download stays in the browser and no dialog opens. Update both the app and the extension.":
    "Sitios como SharePoint y OneDrive solo dan los archivos a quienes han iniciado sesión. En las versiones posteriores a la 1.13.0, FDownly comprueba el enlace con las cookies de tu navegador. Si aun así el sitio envía una página web en lugar del archivo, la descarga se queda en el navegador y no se abre ningún cuadro de diálogo. Actualiza tanto la app como la extensión.",
  "Start these downloads in the browser. Links pasted into FDownly and batch downloads are sent without cookies.":
    "Inicia estas descargas en el navegador. Los enlaces pegados en FDownly y las descargas por lotes se envían sin cookies.",
  "How It Works":
    "Cómo funciona",
  "The extension communicates with the FDownly desktop app through a local HTTP/WebSocket server on `localhost:7899`.":
    "La extensión se comunica con la app de escritorio de FDownly mediante un servidor HTTP/WebSocket local en `localhost:7899`.",
  "Communication Flow":
    "Flujo de comunicación",
  "Intercept":
    "Interceptar",
  "Extension intercepts download or receives right-click action":
    "La extensión intercepta una descarga o recibe una acción del menú contextual",
  "Request":
    "Solicitar",
  "Asks FDownly's local server on localhost:7899 to take the file. If the app cannot get it, the browser keeps the download":
    "Pide al servidor local de FDownly en localhost:7899 que se encargue del archivo. Si la app no puede obtenerlo, el navegador conserva la descarga",
  "Dialog":
    "Diálogo",
  "FDownly opens the New Download dialog":
    "FDownly abre el cuadro de diálogo de nueva descarga",
  "Configure":
    "Configurar",
  "You set destination, queue, and segment count":
    "Eliges el destino, la cola y el número de segmentos",
  "Download":
    "Descargar",
  "Download starts with full multi-segment acceleration":
    "La descarga empieza con toda la aceleración multisegmento",
  "API Endpoints":
    "Endpoints de la API",
  "Method":
    "Método",
  "Path":
    "Ruta",
  "Description":
    "Descripción",
  "Health check":
    "Comprobación de estado",
  "Get app status":
    "Obtiene el estado de la app",
  "List download queues":
    "Muestra las colas de descarga",
  "Pair the browser":
    "Vincula el navegador",
  "List downloads":
    "Muestra las descargas",
  "Check that the app gets the file, not a web page":
    "Comprueba que la app recibe el archivo y no una página web",
  "Show new download dialog":
    "Muestra el cuadro de diálogo de nueva descarga",
  "WebSocket for real-time updates":
    "WebSocket para actualizaciones en tiempo real",
  "Architecture":
    "Arquitectura",
  "Configuration":
    "Configuración",
  "Access extension settings through the popup or options page:":
    "Abre los ajustes de la extensión desde la ventana emergente o la página de opciones:",
  "Enable/Disable":
    "Activar o desactivar",
  "Toggle download interception globally":
    "Activa o desactiva la captura de descargas en todos los sitios",
  "Port":
    "Puerto",
  "Desktop app port (default: 7899)":
    "Puerto de la app de escritorio (por defecto: 7899)",
  "Auto-intercept":
    "Auto-intercept (captura automática)",
  "Automatically intercept browser downloads":
    "Intercepta automáticamente las descargas del navegador",
  "Fallback to browser":
    "Usar el navegador como alternativa",
  "Use browser downloads when FDownly is not running":
    "Usa las descargas del navegador cuando FDownly no está abierto",
  "Intercept patterns":
    "Patrones de captura",
  "File patterns to intercept (e.g., .zip, .exe, .dmg)":
    "Patrones de los archivos que se interceptan (p. ej., .zip, .exe, .dmg)",
  "Troubleshooting":
    "Solución de problemas",
  "Extension Not Connecting":
    "La extensión no se conecta",
  "Ensure FDownly desktop app is running":
    "Asegúrate de que la app de escritorio de FDownly está abierta",
  "Check that the port matches (default: 7899)":
    "Comprueba que el puerto coincide (por defecto: 7899)",
  "Check for the PAIR badge on the extension icon":
    "Comprueba si el icono de la extensión muestra la insignia PAIR",
  "Downloads Not Intercepted":
    "Las descargas no se interceptan",
  "Verify \"Auto-intercept\" is enabled in settings":
    "Comprueba que «Auto-intercept» está activado en los ajustes",
  "Check that the file type matches intercept patterns":
    "Comprueba que el tipo de archivo coincide con los patrones de captura",
  "Ensure the site is not in the disabled list":
    "Asegúrate de que el sitio no está en la lista de sitios desactivados",
  "Files that only the browser can get, and small files it has already saved, stay in the browser":
    "Los archivos que solo puede obtener el navegador y los pequeños que ya ha guardado se quedan en el navegador",
  "Deep Links Not Working":
    "Los enlaces profundos no funcionan",
  "Ensure FDownly is registered as protocol handler":
    "Asegúrate de que FDownly está registrado como gestor del protocolo",
  "On macOS: Check System Settings → Default Apps":
    "En macOS: revisa Ajustes del Sistema → Apps por omisión",
  "Try restarting the desktop app":
    "Prueba a reiniciar la app de escritorio",
  "← CLI Reference":
    "← Referencia de la línea de comandos",
  "Command-line interface":
    "Interfaz de línea de comandos",
  "Architecture →":
    "Arquitectura →",
  "System design and technical details":
    "Diseño del sistema y detalles técnicos",
  "FDownly browser extension — capture downloads from Chrome, Firefox, and Edge.":
    "Extensión del navegador de FDownly: captura descargas de Chrome, Firefox y Edge.",
  "Core Engine":
    "Motor de descarga",
  "Download Engine":
    "El motor de descarga",
  "The `fdownly-core` crate is the heart of FDownly. It handles all download operations and is shared between the desktop app and CLI.":
    "El crate `fdownly-core` es el corazón de FDownly. Se encarga de todas las operaciones de descarga y lo comparten la app de escritorio y la línea de comandos.",
  "Multi-Segment":
    "Multisegmento",
  "Split files into up to 32 parallel segments":
    "Divide los archivos en hasta 32 segmentos paralelos",
  "SQLite Persistence":
    "Persistencia en SQLite",
  "Progress saved atomically after every chunk":
    "El progreso se guarda de forma atómica después de cada bloque",
  "Rate Limiting":
    "Límite de velocidad",
  "Token bucket algorithm for smooth throttling":
    "Algoritmo token bucket para una limitación fluida",
  "Queue Scheduler":
    "Programador de colas",
  "Time-based start/stop with day-of-week rules":
    "Inicio y parada por horario y día de la semana",
  "Auto-Retry":
    "Reintento automático",
  "Exponential backoff with configurable retries":
    "Espera exponencial con un número configurable de reintentos",
  "Crash-Safe":
    "A prueba de fallos",
  "Resume from exact byte position after failures":
    "Continúa desde el byte exacto tras un fallo",
  "Multi-Segment Downloads":
    "Descargas multisegmento",
  "When you download a file, FDownly splits it into multiple segments that download in parallel. Each segment uses its own HTTP connection with a `Range` header, writing directly to the correct file offset.":
    "Cuando descargas un archivo, FDownly lo divide en varios segmentos que se descargan en paralelo. Cada segmento usa su propia conexión HTTP con una cabecera `Range` y escribe directamente en la posición correcta del archivo.",
  "Download Process":
    "Proceso de descarga",
  "Probe":
    "Analizar",
  "HEAD request to get file size and check Accept-Ranges header":
    "Solicitud HEAD para obtener el tamaño del archivo y comprobar la cabecera Accept-Ranges",
  "Plan":
    "Planificar",
  "Calculate segment boundaries based on file size and settings":
    "Calcula los límites de los segmentos según el tamaño del archivo y los ajustes",
  "Spawn":
    "Lanzar",
  "Launch async segment worker tasks, each with its own HTTP connection":
    "Inicia tareas asíncronas, una por segmento, cada una con su propia conexión HTTP",
  "Stream":
    "Transmitir",
  "Stream data in 8KB chunks, writing to correct file offset with seek":
    "Transmite los datos en bloques de 8 KB y los escribe en la posición correcta del archivo",
  "Progress":
    "Progreso",
  "Report progress every 100ms via broadcast channels":
    "Informa del progreso cada 100 ms mediante canales de difusión",
  "Complete":
    "Completar",
  "All segments done — verify file integrity if checksum available":
    "Todos los segmentos listos: verifica la integridad del archivo si hay suma de comprobación",
  "Segment Sizing":
    "Tamaño de los segmentos",
  "Segment count is automatically calculated based on file size:":
    "El número de segmentos se calcula automáticamente según el tamaño del archivo:",
  "File Size":
    "Tamaño del archivo",
  "Segments":
    "Segmentos",
  "Per Segment":
    "Por segmento",
  "Full file":
    "Archivo completo",
  "Variable":
    "Variable",
  "Pause & Resume":
    "Pausar y reanudar",
  "Pausing":
    "Al pausar",
  "Cancel all segment worker tasks":
    "Cancela todas las tareas de los segmentos",
  "Save progress to SQLite immediately":
    "Guarda el progreso en SQLite de inmediato",
  "Record downloaded_bytes per segment":
    "Registra downloaded_bytes en cada segmento",
  "Resuming":
    "Al reanudar",
  "Load segment progress from SQLite":
    "Carga de SQLite el progreso de los segmentos",
  "Restart workers from last byte position":
    "Reinicia las tareas desde la última posición",
  "Use Range: bytes=current-end header":
    "Usa la cabecera Range: bytes=current-end",
  "Speed Limiting":
    "Límite de velocidad",
  "FDownly uses a **token bucket** algorithm for smooth speed limiting. Tokens refill at the rate limit speed, and each segment must acquire tokens before downloading more data.":
    "FDownly usa un algoritmo **token bucket** para limitar la velocidad de forma fluida. Los tokens se reponen al ritmo del límite, y cada segmento debe obtener tokens antes de descargar más datos.",
  "Per-download":
    "Por descarga",
  "Highest priority — overrides queue and global limits":
    "Prioridad máxima: prevalece sobre los límites de la cola y el global",
  "Per-queue":
    "Por cola",
  "Applied to all downloads in the queue":
    "Se aplica a todas las descargas de la cola",
  "Global":
    "Global",
  "App-wide limit across all downloads":
    "Límite de toda la app para el conjunto de las descargas",
  "The `QueueScheduler` runs as a background task, checking schedules every 30 seconds. It automatically starts and stops queues based on configured times and active days.":
    "`QueueScheduler` funciona en segundo plano y comprueba los horarios cada 30 segundos. Inicia y detiene las colas automáticamente según las horas y los días configurados.",
  "Schedule Check (every 30s)":
    "Comprobación del horario (cada 30 s)",
  "For each queue with schedule.enabled = true:":
    "Para cada cola con schedule.enabled = true:",
  "→ Is current day in schedule.days? If not, skip.":
    "→ ¿Está el día actual en schedule.days? Si no, se omite.",
  "→ Is current time ≥ start_time? Start queue.":
    "→ ¿Es la hora actual ≥ start_time? Inicia la cola.",
  "→ Is current time ≥ stop_time? Stop queue.":
    "→ ¿Es la hora actual ≥ stop_time? Detiene la cola.",
  "→ Calculate countdown to next scheduled start.":
    "→ Calcula el tiempo que falta para el próximo inicio.",
  "Retry Policy":
    "Política de reintentos",
  "Setting":
    "Ajuste",
  "Value":
    "Valor",
  "Max retries":
    "Máximo de reintentos",
  "Initial delay":
    "Espera inicial",
  "Backoff":
    "Aumento de la espera",
  "Exponential (1s, 2s, 4s, 8s, 16s)":
    "Exponencial (1 s, 2 s, 4 s, 8 s, 16 s)",
  "Jitter":
    "Variación aleatoria",
  "Error Handling":
    "Gestión de errores",
  "All operations return `Result<T, FDownlyError>`. Errors are logged with context, saved to the download record, surfaced to the UI, and retried when possible.":
    "Todas las operaciones devuelven `Result<T, FDownlyError>`. Los errores se registran con su contexto, se guardan en la descarga, se muestran en la interfaz y se reintentan cuando es posible.",
  "Post-Download Actions":
    "Acciones al terminar",
  "When a queue completes all downloads, these actions can trigger:":
    "Cuando una cola termina todas sus descargas, se pueden ejecutar estas acciones:",
  "Send OS notification":
    "Envía una notificación del sistema",
  "Put computer to sleep":
    "Suspende el ordenador",
  "Shutdown the computer":
    "Apaga el ordenador",
  "Hibernate the computer":
    "Hiberna el ordenador",
  "Execute a custom shell command":
    "Ejecuta un comando personalizado",
  "System design overview":
    "Visión general del diseño del sistema",
  "Contributing →":
    "Cómo contribuir →",
  "How to contribute to FDownly":
    "Cómo contribuir a FDownly",
  "FDownly core download engine — multi-segment downloads, SQLite persistence, and rate limiting internals.":
    "Motor de descarga de FDownly: descargas multisegmento, persistencia en SQLite y límite de velocidad por dentro.",
  "FDownly is a monorepo with a shared Rust core library used by both the desktop app and CLI.":
    "FDownly es un monorepositorio con una biblioteca común en Rust que usan la app de escritorio y la línea de comandos.",
  "Project Structure":
    "Estructura del proyecto",
  "`apps/desktop/` — Tauri + React desktop application":
    "`apps/desktop/` — App de escritorio con Tauri y React",
  "`apps/cli/` — Command-line interface":
    "`apps/cli/` — Línea de comandos",
  "`apps/extension/` — Browser extension (Chrome, Firefox, Edge)":
    "`apps/extension/` — Extensión del navegador (Chrome, Firefox, Edge)",
  "`crates/fdownly-core/` — Core download engine (Rust)":
    "`crates/fdownly-core/` — Motor de descarga (Rust)",
  "`crates/fdownly-types/` — Shared type definitions":
    "`crates/fdownly-types/` — Definiciones de tipos compartidas",
  "Technology Stack":
    "Tecnologías",
  "Frontend":
    "Frontend",
  "UI Framework":
    "Framework de interfaz",
  "Type Safety":
    "Seguridad de tipos",
  "Styling":
    "Estilos",
  "Components":
    "Componentes",
  "State Management":
    "Gestión del estado",
  "Animations":
    "Animaciones",
  "Backend (Rust)":
    "Backend (Rust)",
  "Desktop Framework":
    "Framework de escritorio",
  "Async Runtime":
    "Entorno asíncrono",
  "HTTP Client":
    "Cliente HTTP",
  "Database (SQLite)":
    "Base de datos (SQLite)",
  "Serialization":
    "Serialización",
  "The core download engine (`fdownly-core`) handles all download operations:":
    "El motor de descarga (`fdownly-core`) se encarga de todas las operaciones de descarga:",
  "**Multi-segment downloads** — Splits files into configurable parallel segments":
    "**Descargas multisegmento** — Divide los archivos en un número configurable de segmentos paralelos",
  "**SQLite persistence** — All progress saved atomically, crash-safe":
    "**Persistencia en SQLite** — Todo el progreso se guarda de forma atómica, a prueba de fallos",
  "**Token bucket rate limiting** — Smooth per-download and per-queue speed control":
    "**Límite de velocidad token bucket** — Control fluido de la velocidad por descarga y por cola",
  "**Queue scheduler** — Background scheduler with time-based start/stop":
    "**Programador de colas** — Inicia y detiene las colas en segundo plano según su horario",
  "**Event system** — Real-time progress, status changes via broadcast channels":
    "**Sistema de eventos** — Progreso y cambios de estado en tiempo real mediante canales de difusión",
  "Desktop App Architecture":
    "Arquitectura de la app de escritorio",
  "The desktop app uses Tauri v2 as the framework. The React frontend communicates with the Rust backend through Tauri's IPC system (commands and events). Zustand stores manage frontend state and sync with the backend.":
    "La app de escritorio usa Tauri v2 como framework. El frontend en React se comunica con el backend en Rust mediante el sistema IPC de Tauri (comandos y eventos). Los stores de Zustand gestionan el estado del frontend y lo sincronizan con el backend.",
  "Browser Extension Architecture":
    "Arquitectura de la extensión del navegador",
  "The extension runs a background script that intercepts browser downloads. It communicates with the desktop app through a local HTTP/WebSocket server on port 7899. Content scripts handle deep link navigation and page-level interactions.":
    "La extensión ejecuta un script en segundo plano que intercepta las descargas del navegador. Se comunica con la app de escritorio mediante un servidor HTTP/WebSocket local en el puerto 7899. Los scripts de contenido gestionan los enlaces profundos y las interacciones con la página.",
  "← Back to Getting Started":
    "← Volver a Primeros pasos",
  "FDownly system architecture — Rust core, Tauri desktop, and download engine design.":
    "Arquitectura de FDownly: núcleo en Rust, app de escritorio con Tauri y diseño del motor de descarga.",
  "Contributing":
    "Cómo contribuir",
  "Contributing to FDownly":
    "Contribuir a FDownly",
  "We welcome contributions of all kinds — bug fixes, features, docs, and ideas. Here's how to get started.":
    "Agradecemos todo tipo de contribuciones: correcciones, funciones, documentación e ideas. Así puedes empezar.",
  "Prerequisites":
    "Requisitos previos",
  "Setup":
    "Preparación",
  "Tauri + React desktop application":
    "App de escritorio con Tauri y React",
  "CLI application (Rust)":
    "Línea de comandos (Rust)",
  "Browser extension (WXT)":
    "Extensión del navegador (WXT)",
  "Core download engine (Rust)":
    "Motor de descarga (Rust)",
  "Shared type definitions":
    "Definiciones de tipos compartidas",
  "Development":
    "Desarrollo",
  "Desktop App":
    "App de escritorio",
  "Development mode with hot reload":
    "Modo de desarrollo con recarga en caliente",
  "Build for production":
    "Compila para producción",
  "Run CLI in dev":
    "Ejecuta la línea de comandos en desarrollo",
  "Build release binary":
    "Compila el binario de producción",
  "Chrome dev mode":
    "Modo de desarrollo en Chrome",
  "Firefox dev mode":
    "Modo de desarrollo en Firefox",
  "Build for Chrome":
    "Compila para Chrome",
  "Code Style":
    "Estilo de código",
  "Strict mode enabled, avoid any types":
    "Modo estricto activado; evita los tipos any",
  "One component per file":
    "Un componente por archivo",
  "Functional components with hooks":
    "Componentes funcionales con hooks",
  "Prefer named exports":
    "Da preferencia a las exportaciones con nombre",
  "Follow standard clippy lints":
    "Sigue los lints estándar de clippy",
  "Keep functions focused and small":
    "Funciones pequeñas y con un solo propósito",
  "Document public APIs":
    "Documenta las API públicas",
  "Files under 300 lines when possible":
    "Archivos de menos de 300 líneas cuando sea posible",
  "Submitting Changes":
    "Enviar cambios",
  "Bug Fixes":
    "Corrección de errores",
  "Check if an issue already exists":
    "Comprueba si ya existe una incidencia",
  "Fork the repo and create a branch: fix/issue-description":
    "Haz un fork del repositorio y crea una rama: fix/issue-description",
  "Make your changes and test thoroughly":
    "Haz tus cambios y pruébalos a fondo",
  "Submit a pull request":
    "Envía un pull request",
  "New Features":
    "Funciones nuevas",
  "Open an issue to discuss the feature first":
    "Abre primero una incidencia para hablar de la función",
  "Wait for feedback from maintainers":
    "Espera la respuesta de los responsables del proyecto",
  "Fork and create a branch: feature/feature-name":
    "Haz un fork y crea una rama: feature/feature-name",
  "Implement, test, and submit a PR":
    "Impleméntala, pruébala y envía un PR",
  "Pull Request Guidelines":
    "Normas para los pull requests",
  "Keep PRs focused on a single change":
    "Limita cada PR a un solo cambio",
  "Update documentation if needed":
    "Actualiza la documentación si hace falta",
  "Ensure all tests pass":
    "Asegúrate de que pasan todas las pruebas",
  "Follow the existing code style":
    "Sigue el estilo del código existente",
  "Write a clear PR description":
    "Escribe una descripción clara del PR",
  "Testing":
    "Pruebas",
  "Run Rust tests":
    "Ejecuta las pruebas de Rust",
  "Type check frontend":
    "Comprueba los tipos del frontend",
  "Report a Bug":
    "Informar de un error",
  "Open a GitHub issue":
    "Abre una incidencia en GitHub",
  "Fork on GitHub":
    "Hacer un fork en GitHub",
  "Start contributing":
    "Empieza a contribuir",
  "How to contribute to FDownly — setup, code style, and pull request guidelines.":
    "Cómo contribuir a FDownly: preparación, estilo de código y normas para los pull requests.",
};
