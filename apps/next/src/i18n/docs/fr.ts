import type { DocsText } from "./index";

/**
 * La documentation en français. Les clés sont le texte anglais des pages
 * (src/components/pages/docs) ; voir index.tsx.
 */
export const fr: Record<DocsText, string> = {
  "Introduction":
    "Introduction",
  "What is FDownly?":
    "Qu’est-ce que FDownly ?",
  "FDownly is a free, open-source download manager built from scratch in Rust. It splits files into parallel segments, persists progress in SQLite, and runs on every major platform — with a desktop app, CLI tool, and browser extension.":
    "FDownly est un gestionnaire de téléchargements libre et gratuit, écrit de zéro en Rust. Il découpe les fichiers en segments parallèles, enregistre la progression dans SQLite et fonctionne sur les principales plateformes, avec une app de bureau, une ligne de commande et une extension de navigateur.",
  "Why FDownly?":
    "Pourquoi FDownly ?",
  "IDM costs $25+, only works on Windows, and looks like it hasn't been updated since 2005. Free Download Manager is bloated with ads. Most alternatives lack cross-platform support. FDownly solves all of that.":
    "IDM coûte plus de 25 $, ne fonctionne que sous Windows et semble ne pas avoir changé depuis 2005. Free Download Manager est envahi de publicités. La plupart des autres ne sont pas multiplateformes. FDownly règle tout cela.",
  "Feature":
    "Fonctionnalité",
  "Free & Open Source":
    "Libre et gratuit",
  "Cross-platform":
    "Multiplateforme",
  "Multi-segment downloads":
    "Téléchargements multi-segments",
  "Crash-safe resume":
    "Reprise après un plantage",
  "CLI tool":
    "Ligne de commande",
  "Queue scheduling":
    "Planification des files d’attente",
  "Per-download speed limits":
    "Limite de vitesse par téléchargement",
  "Browser extension":
    "Extension de navigateur",
  "Modern UI":
    "Interface moderne",
  "MIT License":
    "Licence MIT",
  "Architecture at a Glance":
    "L’architecture en bref",
  "FDownly is a monorepo with a shared Rust core. The same download engine powers both the desktop app and the CLI — feature parity is guaranteed.":
    "FDownly est un monodépôt avec un cœur commun en Rust. Le même moteur de téléchargement fait fonctionner l’app de bureau et la ligne de commande, qui offrent donc les mêmes fonctionnalités.",
  "Rust download engine — segments, queues, rate limiting, persistence":
    "Moteur de téléchargement en Rust : segments, files d’attente, limite de vitesse et persistance",
  "Single source of truth for downloads, segments, and settings":
    "Source unique pour les téléchargements, les segments et les paramètres",
  "Crash-safe":
    "Résistant aux plantages",
  "Progress saved atomically after every chunk. Resume after power failures.":
    "La progression est enregistrée de façon atomique après chaque bloc. Reprise possible après une coupure de courant.",
  "Runs Everywhere":
    "Fonctionne partout",
  "Key Features":
    "Fonctionnalités principales",
  "License":
    "Licence",
  "Use, modify, and distribute FDownly freely. No restrictions, no telemetry, no ads.":
    "Utilisez, modifiez et distribuez FDownly librement. Sans restriction, sans télémétrie et sans publicité.",
  "Getting Started →":
    "Premiers pas →",
  "Install and start downloading":
    "Installez FDownly et commencez à télécharger",
  "Core Engine →":
    "Moteur de téléchargement →",
  "How multi-segment downloads work":
    "Comment fonctionnent les téléchargements multi-segments",
  "Why FDownly exists, what makes it different, and how it compares to alternatives like IDM.":
    "Pourquoi FDownly existe, ce qui le rend différent et comment il se compare à des alternatives comme IDM.",
  "Getting Started":
    "Premiers pas",
  "FDownly is a free, open-source download manager built with Rust. This guide covers installation and basic usage.":
    "FDownly est un gestionnaire de téléchargements libre et gratuit écrit en Rust. Ce guide présente l’installation et l’utilisation de base.",
  "Install the Desktop App":
    "Installer l’app de bureau",
  "Download the latest release for your operating system from the [download page](/download) or [GitHub Releases](https://github.com/feguino/fdownly/releases/latest).":
    "Téléchargez la dernière version pour votre système d’exploitation depuis la [page de téléchargement](/download) ou depuis [GitHub Releases](https://github.com/feguino/fdownly/releases/latest).",
  "Installation":
    "Installation",
  "New installs save files in Downloads by default. In List view, click a row to select it. Click the arrow on the right to show or hide details.":
    "Les nouvelles installations enregistrent les fichiers dans Téléchargements par défaut. En vue liste, cliquez sur une ligne pour la sélectionner. Cliquez sur la flèche à droite pour afficher ou masquer les détails.",
  "FDownly 1.14.0 · December 22, 2026":
    "FDownly 1.14.0 · 22 décembre 2026",
  "Choose **+ Add** and paste a file link. Use **Reorder** to move downloads in a manually sorted queue.":
    "Choisissez **+ Ajouter** et collez le lien d’un fichier. Utilisez **Ordre** pour déplacer les téléchargements d’une file triée manuellement.",
  "Select a download in Detailed view and pin the right panel to keep its details and activity visible. Drag the divider to resize it.":
    "Sélectionnez un téléchargement dans la vue détaillée et épinglez le panneau de droite pour garder ses détails et son activité sous les yeux. Faites glisser le séparateur pour le redimensionner.",
  "Search Settings for a preference. Under Downloads, you can pause transfers on metered networks.":
    "Recherchez une option dans les Paramètres. Dans Téléchargements, vous pouvez suspendre les transferts sur les réseaux facturés au volume.",
  "Removed an entry by mistake? Choose **Undo** within 10 seconds. Deleted files cannot be restored this way.":
    "Vous avez retiré une entrée par erreur ? Choisissez **Annuler** dans les 10 secondes. Les fichiers supprimés ne peuvent pas être restaurés ainsi.",
  "Connect Your Browser":
    "Connecter votre navigateur",
  "Version 1.14.0 includes the extension. Open **Settings → Browser Integration** and follow the [browser setup guide](/docs/extension) to load and pair it.":
    "La version 1.14.0 inclut l’extension. Ouvrez **Paramètres → Intégration au navigateur** et suivez le [guide de configuration du navigateur](/docs/extension) pour la charger et l’appairer.",
  "Install the CLI":
    "Installer la ligne de commande",
  "The CLI shares the same core engine as the desktop app. Install it from source:":
    "La ligne de commande utilise le même moteur que l’app de bureau. Installez-la depuis le code source :",
  "Terminal":
    "Terminal",
  "Quick Start":
    "Démarrage rapide",
  "Start a download from the command line:":
    "Lancez un téléchargement depuis la ligne de commande :",
  "Next Steps":
    "Étapes suivantes",
  "CLI Reference →":
    "Référence de la ligne de commande →",
  "Commands, options, and automation":
    "Commandes, options et automatisation",
  "Browser Extension →":
    "Extension de navigateur →",
  "Capture downloads from your browser":
    "Capturez les téléchargements de votre navigateur",
  "Install FDownly and start downloading — getting started guide.":
    "Installez FDownly et commencez à télécharger : guide de premiers pas.",
  "CLI Reference":
    "Référence de la ligne de commande",
  "The `fdownly` CLI provides full command-line access to FDownly's download engine. It shares the same core library (`fdownly-core`) as the desktop app.":
    "La commande `fdownly` donne un accès complet au moteur de téléchargement de FDownly depuis le terminal. Elle utilise la même bibliothèque (`fdownly-core`) que l’app de bureau.",
  "Install":
    "Installer",
  "Basic Usage":
    "Utilisation de base",
  "Advanced Usage":
    "Utilisation avancée",
  "Queue management, batch imports, and URL probing:":
    "Gestion des files d’attente, importation par lots et analyse de liens :",
  "Download Management":
    "Gestion des téléchargements",
  "`fdownly add <URL>` — Add a new download":
    "`fdownly add <URL>` — Ajoute un téléchargement",
  "`fdownly list` — List all downloads":
    "`fdownly list` — Affiche tous les téléchargements",
  "`fdownly info <ID>` — Show download details":
    "`fdownly info <ID>` — Affiche les détails d’un téléchargement",
  "`fdownly pause <ID>` — Pause a download":
    "`fdownly pause <ID>` — Met un téléchargement en pause",
  "`fdownly resume <ID>` — Resume a download":
    "`fdownly resume <ID>` — Reprend un téléchargement",
  "`fdownly cancel <ID>` — Cancel a download":
    "`fdownly cancel <ID>` — Annule un téléchargement",
  "`fdownly delete <ID>` — Delete a download":
    "`fdownly delete <ID>` — Supprime un téléchargement",
  "Options":
    "Options",
  "`-o, --output <PATH>` — Save location":
    "`-o, --output <PATH>` — Dossier de destination",
  "`-q, --queue <QUEUE_ID>` — Add to specific queue":
    "`-q, --queue <QUEUE_ID>` — Ajoute le téléchargement à une file précise",
  "`-s, --segments <N>` — Number of parallel segments":
    "`-s, --segments <N>` — Nombre de segments parallèles",
  "`-n, --now` — Start immediately":
    "`-n, --now` — Démarre immédiatement",
  "`--with-file` — Delete downloaded file when deleting":
    "`--with-file` — Supprime aussi le fichier quand on supprime un téléchargement",
  "Queue Commands":
    "Commandes des files d’attente",
  "`fdownly queue list` — List all queues":
    "`fdownly queue list` — Affiche toutes les files",
  "`fdownly queue create <NAME>` — Create a queue":
    "`fdownly queue create <NAME>` — Crée une file",
  "`fdownly queue delete <ID>` — Delete a queue":
    "`fdownly queue delete <ID>` — Supprime une file",
  "`fdownly queue start <ID>` — Start a queue":
    "`fdownly queue start <ID>` — Démarre une file",
  "`fdownly queue stop <ID>` — Stop a queue":
    "`fdownly queue stop <ID>` — Arrête une file",
  "Next: Browser Extension →":
    "Suite : Extension de navigateur →",
  "CLI Documentation":
    "Documentation de la ligne de commande",
  "FDownly CLI — full command-line reference for automation and scripting.":
    "Ligne de commande de FDownly : référence complète pour l’automatisation et les scripts.",
  "Auto-Intercept":
    "Interception automatique",
  "Automatically intercepts browser downloads and sends them to FDownly for accelerated downloading.":
    "Intercepte automatiquement les téléchargements du navigateur et les envoie à FDownly pour les accélérer.",
  "Context Menu":
    "Menu contextuel",
  "Right-click any link to download with FDownly. Works on files, images, and media.":
    "Faites un clic droit sur un lien pour le télécharger avec FDownly. Fonctionne avec les fichiers, les images et les médias.",
  "Batch Downloads":
    "Téléchargements par lots",
  "Download all links on a page at once. Filters by file type and pattern.":
    "Téléchargez d’un coup tous les liens d’une page. Filtre par type de fichier et par motif.",
  "Per-Site Settings":
    "Réglages par site",
  "Disable FDownly on specific websites. Your rules are synced across browser sessions.":
    "Désactivez FDownly sur certains sites. Vos règles sont synchronisées entre les sessions du navigateur.",
  "Cookie-Based Auth":
    "Authentification par cookies",
  "Passes the cookies for a link to FDownly, so downloads work on sites where you are signed in.":
    "Transmet à FDownly les cookies du lien, pour que les téléchargements fonctionnent sur les sites où vous êtes connecté.",
  "Real-time Status":
    "État en temps réel",
  "Shows connection status and active downloads in the popup. Visual feedback for every action.":
    "Affiche l’état de la connexion et les téléchargements actifs dans la fenêtre de l’extension. Chaque action a un retour visuel.",
  "Background Script":
    "Script d’arrière-plan",
  "Manages extension lifecycle, handles download interception, communicates with the desktop app, and sets up context menus.":
    "Gère le cycle de vie de l’extension, intercepte les téléchargements, communique avec l’app de bureau et met en place les menus contextuels.",
  "Content Script":
    "Script de contenu",
  "Runs on web pages. Detects downloadable links, handles deep link opening for dialogs, and collects page information.":
    "S’exécute dans les pages web. Détecte les liens téléchargeables, ouvre les liens profonds pour les boîtes de dialogue et recueille des informations sur la page.",
  "Popup UI":
    "Fenêtre de l’extension",
  "Shows extension status, displays active downloads, and allows quick configuration without leaving the page.":
    "Affiche l’état de l’extension et les téléchargements actifs, et permet des réglages rapides sans quitter la page.",
  "API Client":
    "Client de l’API",
  "WebSocket and HTTP client for desktop app communication. Handles request/response matching and connection lifecycle.":
    "Client WebSocket et HTTP pour communiquer avec l’app de bureau. Associe les requêtes aux réponses et gère la connexion.",
  "Browser Extension":
    "Extension de navigateur",
  "Seamless integration between your web browser and FDownly desktop app. Capture downloads from Chrome, Firefox, and Edge.":
    "Relie votre navigateur à l’app de bureau FDownly. Capturez les téléchargements de Chrome, Firefox et Edge.",
  "& Brave":
    "et Brave",
  "Temporary add-on":
    "Module temporaire",
  "Features":
    "Fonctionnalités",
  "Set Up the Bundled Extension":
    "Configurer l’extension incluse",
  "Choose your browser at the first start, or later in **Settings → Browser Integration**. FDownly starts it and shows the address and folder to paste. The extension then pairs by itself in Chrome, Edge, Brave and Firefox. With a portable copy or the Microsoft Store version, keep the app running and load the extension within five minutes to pair automatically.":
    "Choisissez votre navigateur au premier lancement, ou plus tard dans **Paramètres → Intégration au navigateur**. FDownly l’ouvre et affiche l’adresse et le dossier à coller. L’extension s’appaire ensuite d’elle-même dans Chrome, Edge, Brave et Firefox. Avec une copie portable ou la version Microsoft Store, laissez l’app ouverte et chargez l’extension dans les cinq minutes pour un appairage automatique.",
  "Chrome, Edge and Brave":
    "Chrome, Edge et Brave",
  "Open `chrome://extensions`, `edge://extensions` or `brave://extensions`. Enable Developer mode, choose **Load unpacked** and select the `chrome-mv3` folder.":
    "Ouvrez `chrome://extensions`, `edge://extensions` ou `brave://extensions`. Activez le mode développeur, choisissez **Charger l’extension non empaquetée** (Load unpacked) et sélectionnez le dossier `chrome-mv3`.",
  "Firefox 109 or later":
    "Firefox 109 ou version ultérieure",
  "Open `about:debugging#/runtime/this-firefox`, choose **Load Temporary Add-on** and select `firefox-mv2/manifest.json`. Firefox removes temporary extensions on restart.":
    "Ouvrez `about:debugging#/runtime/this-firefox`, choisissez **Charger un module complémentaire temporaire** (Load Temporary Add-on) et sélectionnez `firefox-mv2/manifest.json`. Firefox retire les extensions temporaires au redémarrage.",
  "Manual Setup":
    "Configuration manuelle",
  "For a separate install, extract the matching ZIP from [GitHub Releases](https://github.com/feguino/fdownly/releases) and load it as described above. If the extension shows PAIR, choose **Pair automatically** in the extension options. If that fails, choose **Pair browser** in Browser Integration and enter the code in the extension options. Use a fresh code for each browser.":
    "Pour une installation séparée, extrayez le ZIP correspondant depuis [GitHub Releases](https://github.com/feguino/fdownly/releases) et chargez-le comme indiqué ci-dessus. Si l’extension affiche PAIR, choisissez **Appairer automatiquement** dans les options de l’extension. Si cela échoue, choisissez **Appairer un navigateur** dans Intégration au navigateur et saisissez le code dans les options de l’extension. Utilisez un nouveau code pour chaque navigateur.",
  "PDFs and Expired Links":
    "PDF et liens expirés",
  "In 1.13.0, PDF viewer saves, including those from Adobe Acrobat, stay in the browser when the viewer cannot provide a direct file link.":
    "Dans la version 1.13.0, les PDF enregistrés depuis une visionneuse, y compris celle d’Adobe Acrobat, restent dans le navigateur lorsque la visionneuse ne peut pas fournir de lien direct vers le fichier.",
  "If a signed HTTPS link expires, refresh the original page and leave its tab active. Right-click the failed download in FDownly to renew the link. The extension needs a single matching link on a page with the same origin.":
    "Si un lien HTTPS signé expire, actualisez la page d’origine et gardez son onglet actif. Faites un clic droit sur le téléchargement échoué dans FDownly pour renouveler le lien. L’extension doit trouver un seul lien correspondant sur une page de la même origine.",
  "Files Behind a Sign-in":
    "Fichiers nécessitant une connexion",
  "Sites such as SharePoint and OneDrive give files only to signed-in users. In versions after 1.13.0, FDownly checks the link with your browser's cookies. If the site still sends a web page instead of the file, the download stays in the browser and no dialog opens. Update both the app and the extension.":
    "Des sites comme SharePoint et OneDrive ne donnent les fichiers qu’aux utilisateurs connectés. Dans les versions ultérieures à la 1.13.0, FDownly vérifie le lien avec les cookies de votre navigateur. Si le site envoie malgré tout une page web au lieu du fichier, le téléchargement reste dans le navigateur et aucune boîte de dialogue ne s’ouvre. Mettez à jour l’app et l’extension.",
  "Start these downloads in the browser. Links pasted into FDownly and batch downloads are sent without cookies.":
    "Lancez ces téléchargements dans le navigateur. Les liens collés dans FDownly et les téléchargements par lots sont envoyés sans cookies.",
  "How It Works":
    "Fonctionnement",
  "The extension communicates with the FDownly desktop app through a local HTTP/WebSocket server on `localhost:7899`.":
    "L’extension communique avec l’app de bureau FDownly par un serveur HTTP/WebSocket local sur `localhost:7899`.",
  "Communication Flow":
    "Flux de communication",
  "Intercept":
    "Intercepter",
  "Extension intercepts download or receives right-click action":
    "L’extension intercepte un téléchargement ou reçoit une action du menu contextuel",
  "Request":
    "Demander",
  "Asks FDownly's local server on localhost:7899 to take the file. If the app cannot get it, the browser keeps the download":
    "Demande au serveur local de FDownly sur localhost:7899 de prendre le fichier. Si l’app ne peut pas l’obtenir, le navigateur garde le téléchargement",
  "Dialog":
    "Dialogue",
  "FDownly opens the New Download dialog":
    "FDownly ouvre la boîte de dialogue de nouveau téléchargement",
  "Configure":
    "Configurer",
  "You set destination, queue, and segment count":
    "Vous choisissez la destination, la file et le nombre de segments",
  "Download":
    "Télécharger",
  "Download starts with full multi-segment acceleration":
    "Le téléchargement démarre avec toute l’accélération multi-segments",
  "API Endpoints":
    "Points d’accès de l’API",
  "Method":
    "Méthode",
  "Path":
    "Chemin",
  "Description":
    "Description",
  "Health check":
    "Vérification de l’état",
  "Get app status":
    "Donne l’état de l’app",
  "List download queues":
    "Liste les files d’attente",
  "Pair the browser":
    "Appaire le navigateur",
  "List downloads":
    "Liste les téléchargements",
  "Check that the app gets the file, not a web page":
    "Vérifie que l’app obtient le fichier et non une page web",
  "Show new download dialog":
    "Affiche la boîte de dialogue de nouveau téléchargement",
  "WebSocket for real-time updates":
    "WebSocket pour les mises à jour en temps réel",
  "Architecture":
    "Architecture",
  "Configuration":
    "Configuration",
  "Access extension settings through the popup or options page:":
    "Ouvrez les réglages de l’extension depuis sa fenêtre ou sa page d’options :",
  "Enable/Disable":
    "Activer ou désactiver",
  "Toggle download interception globally":
    "Active ou désactive l’interception des téléchargements sur tous les sites",
  "Port":
    "Port",
  "Desktop app port (default: 7899)":
    "Port de l’app de bureau (par défaut : 7899)",
  "Auto-intercept":
    "Auto-intercept (interception automatique)",
  "Automatically intercept browser downloads":
    "Intercepte automatiquement les téléchargements du navigateur",
  "Fallback to browser":
    "Repli sur le navigateur",
  "Use browser downloads when FDownly is not running":
    "Utilise les téléchargements du navigateur quand FDownly n’est pas ouvert",
  "Intercept patterns":
    "Motifs d’interception",
  "File patterns to intercept (e.g., .zip, .exe, .dmg)":
    "Motifs des fichiers à intercepter (par ex. .zip, .exe, .dmg)",
  "Troubleshooting":
    "Dépannage",
  "Extension Not Connecting":
    "L’extension ne se connecte pas",
  "Ensure FDownly desktop app is running":
    "Assurez-vous que l’app de bureau FDownly est ouverte",
  "Check that the port matches (default: 7899)":
    "Vérifiez que le port correspond (par défaut : 7899)",
  "Check for the PAIR badge on the extension icon":
    "Vérifiez si l’icône de l’extension affiche le badge PAIR",
  "Downloads Not Intercepted":
    "Les téléchargements ne sont pas interceptés",
  "Verify \"Auto-intercept\" is enabled in settings":
    "Vérifiez que « Auto-intercept » est activé dans les réglages",
  "Check that the file type matches intercept patterns":
    "Vérifiez que le type de fichier correspond aux motifs d’interception",
  "Ensure the site is not in the disabled list":
    "Assurez-vous que le site n’est pas dans la liste des sites désactivés",
  "Files that only the browser can get, and small files it has already saved, stay in the browser":
    "Les fichiers que seul le navigateur peut obtenir et les petits fichiers qu’il a déjà enregistrés restent dans le navigateur",
  "Deep Links Not Working":
    "Les liens profonds ne fonctionnent pas",
  "Ensure FDownly is registered as protocol handler":
    "Assurez-vous que FDownly est enregistré comme gestionnaire du protocole",
  "On macOS: Check System Settings → Default Apps":
    "Sous macOS : vérifiez Réglages Système → Apps par défaut",
  "Try restarting the desktop app":
    "Essayez de redémarrer l’app de bureau",
  "← CLI Reference":
    "← Référence de la ligne de commande",
  "Command-line interface":
    "Interface en ligne de commande",
  "Architecture →":
    "Architecture →",
  "System design and technical details":
    "Conception du système et détails techniques",
  "FDownly browser extension — capture downloads from Chrome, Firefox, and Edge.":
    "Extension de navigateur FDownly : capturez les téléchargements de Chrome, Firefox et Edge.",
  "Core Engine":
    "Moteur de téléchargement",
  "Download Engine":
    "Le moteur de téléchargement",
  "The `fdownly-core` crate is the heart of FDownly. It handles all download operations and is shared between the desktop app and CLI.":
    "Le crate `fdownly-core` est le cœur de FDownly. Il gère toutes les opérations de téléchargement et est partagé entre l’app de bureau et la ligne de commande.",
  "Multi-Segment":
    "Multi-segments",
  "Split files into up to 32 parallel segments":
    "Découpe les fichiers en 32 segments parallèles au maximum",
  "SQLite Persistence":
    "Persistance SQLite",
  "Progress saved atomically after every chunk":
    "La progression est enregistrée de façon atomique après chaque bloc",
  "Rate Limiting":
    "Limite de vitesse",
  "Token bucket algorithm for smooth throttling":
    "Algorithme token bucket pour une limitation fluide",
  "Queue Scheduler":
    "Planificateur de files",
  "Time-based start/stop with day-of-week rules":
    "Démarrage et arrêt selon l’heure et le jour de la semaine",
  "Auto-Retry":
    "Nouvel essai automatique",
  "Exponential backoff with configurable retries":
    "Attente exponentielle avec un nombre d’essais configurable",
  "Crash-Safe":
    "Résistant aux plantages",
  "Resume from exact byte position after failures":
    "Reprend à l’octet exact après une panne",
  "Multi-Segment Downloads":
    "Téléchargements multi-segments",
  "When you download a file, FDownly splits it into multiple segments that download in parallel. Each segment uses its own HTTP connection with a `Range` header, writing directly to the correct file offset.":
    "Quand vous téléchargez un fichier, FDownly le découpe en plusieurs segments téléchargés en parallèle. Chaque segment utilise sa propre connexion HTTP avec un en-tête `Range` et écrit directement à la bonne position dans le fichier.",
  "Download Process":
    "Déroulement d’un téléchargement",
  "Probe":
    "Analyser",
  "HEAD request to get file size and check Accept-Ranges header":
    "Requête HEAD pour obtenir la taille du fichier et vérifier l’en-tête Accept-Ranges",
  "Plan":
    "Planifier",
  "Calculate segment boundaries based on file size and settings":
    "Calcule les limites des segments selon la taille du fichier et les paramètres",
  "Spawn":
    "Lancer",
  "Launch async segment worker tasks, each with its own HTTP connection":
    "Lance une tâche asynchrone par segment, chacune avec sa propre connexion HTTP",
  "Stream":
    "Transférer",
  "Stream data in 8KB chunks, writing to correct file offset with seek":
    "Transfère les données par blocs de 8 Ko et les écrit à la bonne position dans le fichier",
  "Progress":
    "Progression",
  "Report progress every 100ms via broadcast channels":
    "Signale la progression toutes les 100 ms par des canaux de diffusion",
  "Complete":
    "Terminer",
  "All segments done — verify file integrity if checksum available":
    "Tous les segments sont prêts : vérifie l’intégrité du fichier si une somme de contrôle existe",
  "Segment Sizing":
    "Taille des segments",
  "Segment count is automatically calculated based on file size:":
    "Le nombre de segments est calculé automatiquement selon la taille du fichier :",
  "File Size":
    "Taille du fichier",
  "Segments":
    "Segments",
  "Per Segment":
    "Par segment",
  "Full file":
    "Fichier entier",
  "Variable":
    "Variable",
  "Pause & Resume":
    "Pause et reprise",
  "Pausing":
    "À la mise en pause",
  "Cancel all segment worker tasks":
    "Annule toutes les tâches des segments",
  "Save progress to SQLite immediately":
    "Enregistre aussitôt la progression dans SQLite",
  "Record downloaded_bytes per segment":
    "Note downloaded_bytes pour chaque segment",
  "Resuming":
    "À la reprise",
  "Load segment progress from SQLite":
    "Charge la progression des segments depuis SQLite",
  "Restart workers from last byte position":
    "Relance les tâches à partir de la dernière position",
  "Use Range: bytes=current-end header":
    "Utilise l’en-tête Range: bytes=current-end",
  "Speed Limiting":
    "Limitation de la vitesse",
  "FDownly uses a **token bucket** algorithm for smooth speed limiting. Tokens refill at the rate limit speed, and each segment must acquire tokens before downloading more data.":
    "FDownly utilise un algorithme **token bucket** pour limiter la vitesse en douceur. Les jetons se renouvellent au rythme de la limite, et chaque segment doit en obtenir avant de télécharger d’autres données.",
  "Per-download":
    "Par téléchargement",
  "Highest priority — overrides queue and global limits":
    "Priorité la plus haute : prévaut sur les limites de la file et globale",
  "Per-queue":
    "Par file",
  "Applied to all downloads in the queue":
    "S’applique à tous les téléchargements de la file",
  "Global":
    "Globale",
  "App-wide limit across all downloads":
    "Limite de toute l’app pour l’ensemble des téléchargements",
  "The `QueueScheduler` runs as a background task, checking schedules every 30 seconds. It automatically starts and stops queues based on configured times and active days.":
    "`QueueScheduler` tourne en arrière-plan et vérifie les horaires toutes les 30 secondes. Il démarre et arrête automatiquement les files selon les heures et les jours configurés.",
  "Schedule Check (every 30s)":
    "Vérification des horaires (toutes les 30 s)",
  "For each queue with schedule.enabled = true:":
    "Pour chaque file avec schedule.enabled = true :",
  "→ Is current day in schedule.days? If not, skip.":
    "→ Le jour actuel est-il dans schedule.days ? Sinon, passer.",
  "→ Is current time ≥ start_time? Start queue.":
    "→ L’heure actuelle est-elle ≥ start_time ? Démarrer la file.",
  "→ Is current time ≥ stop_time? Stop queue.":
    "→ L’heure actuelle est-elle ≥ stop_time ? Arrêter la file.",
  "→ Calculate countdown to next scheduled start.":
    "→ Calculer le temps restant avant le prochain démarrage.",
  "Retry Policy":
    "Politique de nouvel essai",
  "Setting":
    "Réglage",
  "Value":
    "Valeur",
  "Max retries":
    "Nombre maximal d’essais",
  "Initial delay":
    "Attente initiale",
  "Backoff":
    "Allongement de l’attente",
  "Exponential (1s, 2s, 4s, 8s, 16s)":
    "Exponentiel (1 s, 2 s, 4 s, 8 s, 16 s)",
  "Jitter":
    "Variation aléatoire",
  "Error Handling":
    "Gestion des erreurs",
  "All operations return `Result<T, FDownlyError>`. Errors are logged with context, saved to the download record, surfaced to the UI, and retried when possible.":
    "Toutes les opérations renvoient `Result<T, FDownlyError>`. Les erreurs sont journalisées avec leur contexte, enregistrées avec le téléchargement, affichées dans l’interface, et l’opération est retentée quand c’est possible.",
  "Post-Download Actions":
    "Actions après les téléchargements",
  "When a queue completes all downloads, these actions can trigger:":
    "Quand une file a terminé tous ses téléchargements, ces actions peuvent se déclencher :",
  "Send OS notification":
    "Envoie une notification du système",
  "Put computer to sleep":
    "Met l’ordinateur en veille",
  "Shutdown the computer":
    "Éteint l’ordinateur",
  "Hibernate the computer":
    "Met l’ordinateur en veille prolongée",
  "Execute a custom shell command":
    "Exécute une commande personnalisée",
  "System design overview":
    "Vue d’ensemble de la conception du système",
  "Contributing →":
    "Contribuer →",
  "How to contribute to FDownly":
    "Comment contribuer à FDownly",
  "FDownly core download engine — multi-segment downloads, SQLite persistence, and rate limiting internals.":
    "Moteur de téléchargement de FDownly : téléchargements multi-segments, persistance SQLite et limitation de la vitesse en détail.",
  "FDownly is a monorepo with a shared Rust core library used by both the desktop app and CLI.":
    "FDownly est un monodépôt avec une bibliothèque commune en Rust, utilisée par l’app de bureau et la ligne de commande.",
  "Project Structure":
    "Structure du projet",
  "`apps/desktop/` — Tauri + React desktop application":
    "`apps/desktop/` — App de bureau avec Tauri et React",
  "`apps/cli/` — Command-line interface":
    "`apps/cli/` — Ligne de commande",
  "`apps/extension/` — Browser extension (Chrome, Firefox, Edge)":
    "`apps/extension/` — Extension de navigateur (Chrome, Firefox, Edge)",
  "`crates/fdownly-core/` — Core download engine (Rust)":
    "`crates/fdownly-core/` — Moteur de téléchargement (Rust)",
  "`crates/fdownly-types/` — Shared type definitions":
    "`crates/fdownly-types/` — Définitions de types partagées",
  "Technology Stack":
    "Technologies",
  "Frontend":
    "Frontend",
  "UI Framework":
    "Framework d’interface",
  "Type Safety":
    "Sûreté du typage",
  "Styling":
    "Styles",
  "Components":
    "Composants",
  "State Management":
    "Gestion de l’état",
  "Animations":
    "Animations",
  "Backend (Rust)":
    "Backend (Rust)",
  "Desktop Framework":
    "Framework de bureau",
  "Async Runtime":
    "Environnement asynchrone",
  "HTTP Client":
    "Client HTTP",
  "Database (SQLite)":
    "Base de données (SQLite)",
  "Serialization":
    "Sérialisation",
  "The core download engine (`fdownly-core`) handles all download operations:":
    "Le moteur de téléchargement (`fdownly-core`) gère toutes les opérations de téléchargement :",
  "**Multi-segment downloads** — Splits files into configurable parallel segments":
    "**Téléchargements multi-segments** — Découpe les fichiers en un nombre configurable de segments parallèles",
  "**SQLite persistence** — All progress saved atomically, crash-safe":
    "**Persistance SQLite** — Toute la progression est enregistrée de façon atomique et résiste aux plantages",
  "**Token bucket rate limiting** — Smooth per-download and per-queue speed control":
    "**Limite de vitesse token bucket** — Contrôle fluide de la vitesse par téléchargement et par file",
  "**Queue scheduler** — Background scheduler with time-based start/stop":
    "**Planificateur de files** — Démarre et arrête les files en arrière-plan selon leurs horaires",
  "**Event system** — Real-time progress, status changes via broadcast channels":
    "**Système d’événements** — Progression et changements d’état en temps réel par des canaux de diffusion",
  "Desktop App Architecture":
    "Architecture de l’app de bureau",
  "The desktop app uses Tauri v2 as the framework. The React frontend communicates with the Rust backend through Tauri's IPC system (commands and events). Zustand stores manage frontend state and sync with the backend.":
    "L’app de bureau utilise le framework Tauri v2. Le frontend React communique avec le backend Rust par le système IPC de Tauri (commandes et événements). Les stores Zustand gèrent l’état du frontend et le synchronisent avec le backend.",
  "Browser Extension Architecture":
    "Architecture de l’extension de navigateur",
  "The extension runs a background script that intercepts browser downloads. It communicates with the desktop app through a local HTTP/WebSocket server on port 7899. Content scripts handle deep link navigation and page-level interactions.":
    "L’extension exécute un script d’arrière-plan qui intercepte les téléchargements du navigateur. Elle communique avec l’app de bureau par un serveur HTTP/WebSocket local sur le port 7899. Les scripts de contenu gèrent les liens profonds et les interactions avec la page.",
  "← Back to Getting Started":
    "← Retour aux premiers pas",
  "FDownly system architecture — Rust core, Tauri desktop, and download engine design.":
    "Architecture de FDownly : cœur en Rust, app de bureau Tauri et conception du moteur de téléchargement.",
  "Contributing":
    "Contribuer",
  "Contributing to FDownly":
    "Contribuer à FDownly",
  "We welcome contributions of all kinds — bug fixes, features, docs, and ideas. Here's how to get started.":
    "Toutes les contributions sont les bienvenues : corrections, fonctionnalités, documentation et idées. Voici comment commencer.",
  "Prerequisites":
    "Prérequis",
  "Setup":
    "Mise en place",
  "Tauri + React desktop application":
    "App de bureau avec Tauri et React",
  "CLI application (Rust)":
    "Ligne de commande (Rust)",
  "Browser extension (WXT)":
    "Extension de navigateur (WXT)",
  "Core download engine (Rust)":
    "Moteur de téléchargement (Rust)",
  "Shared type definitions":
    "Définitions de types partagées",
  "Development":
    "Développement",
  "Desktop App":
    "App de bureau",
  "Development mode with hot reload":
    "Mode développement avec rechargement à chaud",
  "Build for production":
    "Compile pour la production",
  "Run CLI in dev":
    "Lance la ligne de commande en développement",
  "Build release binary":
    "Compile le binaire de production",
  "Chrome dev mode":
    "Mode développement pour Chrome",
  "Firefox dev mode":
    "Mode développement pour Firefox",
  "Build for Chrome":
    "Compile pour Chrome",
  "Code Style":
    "Style de code",
  "Strict mode enabled, avoid any types":
    "Mode strict activé ; évitez les types any",
  "One component per file":
    "Un composant par fichier",
  "Functional components with hooks":
    "Composants fonctionnels avec des hooks",
  "Prefer named exports":
    "Préférez les exports nommés",
  "Follow standard clippy lints":
    "Suivez les lints standard de clippy",
  "Keep functions focused and small":
    "Des fonctions courtes, avec un seul but",
  "Document public APIs":
    "Documentez les API publiques",
  "Files under 300 lines when possible":
    "Des fichiers de moins de 300 lignes si possible",
  "Submitting Changes":
    "Proposer des modifications",
  "Bug Fixes":
    "Corrections de bugs",
  "Check if an issue already exists":
    "Vérifiez si un ticket existe déjà",
  "Fork the repo and create a branch: fix/issue-description":
    "Créez un fork du dépôt et une branche : fix/issue-description",
  "Make your changes and test thoroughly":
    "Faites vos modifications et testez-les soigneusement",
  "Submit a pull request":
    "Envoyez une pull request",
  "New Features":
    "Nouvelles fonctionnalités",
  "Open an issue to discuss the feature first":
    "Ouvrez d’abord un ticket pour discuter de la fonctionnalité",
  "Wait for feedback from maintainers":
    "Attendez le retour des mainteneurs",
  "Fork and create a branch: feature/feature-name":
    "Créez un fork et une branche : feature/feature-name",
  "Implement, test, and submit a PR":
    "Développez, testez et envoyez une PR",
  "Pull Request Guidelines":
    "Règles pour les pull requests",
  "Keep PRs focused on a single change":
    "Limitez chaque PR à une seule modification",
  "Update documentation if needed":
    "Mettez à jour la documentation si nécessaire",
  "Ensure all tests pass":
    "Assurez-vous que tous les tests passent",
  "Follow the existing code style":
    "Respectez le style du code existant",
  "Write a clear PR description":
    "Rédigez une description claire de la PR",
  "Testing":
    "Tests",
  "Run Rust tests":
    "Lance les tests Rust",
  "Type check frontend":
    "Vérifie les types du frontend",
  "Report a Bug":
    "Signaler un bug",
  "Open a GitHub issue":
    "Ouvrez un ticket sur GitHub",
  "Fork on GitHub":
    "Créer un fork sur GitHub",
  "Start contributing":
    "Commencez à contribuer",
  "How to contribute to FDownly — setup, code style, and pull request guidelines.":
    "Comment contribuer à FDownly : mise en place, style de code et règles pour les pull requests.",
};
