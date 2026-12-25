//! Lightweight UI translations for the Lphant web front-end.
//!
//! English is the source language and fallback. Supported locales are
//! `en-US`, `es-ES`, `eu-ES` and `fr-FR`; the `Language` property in
//! `config.xml` selects the active locale.

use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Es,
    Eu,
    Fr,
}

impl Lang {
    pub fn from_config(value: Option<&str>) -> Self {
        let Some(value) = value else {
            return Self::En;
        };
        let base = value
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match base.as_str() {
            "es" => Self::Es,
            "eu" => Self::Eu,
            "fr" => Self::Fr,
            _ => Self::En,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en-US",
            Self::Es => "es-ES",
            Self::Eu => "eu-ES",
            Self::Fr => "fr-FR",
        }
    }

    pub const ALL: [Self; 4] = [Self::En, Self::Es, Self::Eu, Self::Fr];
}

/// (English source key, Español, Euskara, Français)
type Entry = (&'static str, &'static str, &'static str, &'static str);

const ENTRIES: &[Entry] = &[
    ("Home", "Inicio", "Hasiera", "Accueil"),
    ("Search", "Buscar", "Bilaketa", "Rechercher"),
    ("Files", "Archivos", "Fitxategiak", "Fichiers"),
    ("Servers", "Servidores", "Zerbitzariak", "Serveurs"),
    ("Config", "Configuración", "Konfigurazioa", "Configuration"),
    ("Status", "Estado", "Egoera", "État"),
    ("Logout", "Cerrar sesión", "Saioa amaitu", "Déconnexion"),
    ("Login", "Iniciar sesión", "Saioa hasi", "Connexion"),
    ("lphant home", "inicio de lphant", "lphant hasiera", "accueil lphant"),
    ("Open navigation", "Abrir navegación", "Ireki nabigazioa", "Ouvrir la navigation"),
    ("Close navigation", "Cerrar navegación", "Itxi nabigazioa", "Fermer la navigation"),
    ("Primary", "Principal", "Nagusia", "Principal"),
    ("Sign in to manage your downloads.", "Inicia sesión para gestionar tus descargas.", "Hasi saioa zure deskargak kudeatzeko.", "Connectez-vous pour gérer vos téléchargements."),
    ("Password", "Contraseña", "Pasahitza", "Mot de passe"),
    ("Sign in", "Iniciar sesión", "Hasi saioa", "Se connecter"),
    ("Incorrect password. Try again.", "Contraseña incorrecta. Inténtalo de nuevo.", "Pasahitz okerra. Saiatu berriro.", "Mot de passe incorrect. Réessayez."),
    ("Confirm action", "Confirmar acción", "Berretsi ekintza", "Confirmer l'action"),
    ("Keep", "Conservar", "Mantendu", "Conserver"),
    ("Confirm", "Confirmar", "Berretsi", "Confirmer"),
    ("Saved", "Guardado", "Gordeta", "Enregistré"),
    ("Saving…", "Guardando…", "Gordetzen…", "Enregistrement…"),
    ("Saving", "Guardando", "Gordetzen", "Enregistrement"),
    ("Working…", "Trabajando…", "Lanean…", "En cours…"),
    ("Done", "Hecho", "Eginda", "Terminé"),
    ("Sending…", "Enviando…", "Bidaltzen…", "Envoi…"),
    ("Added", "Añadido", "Gehituta", "Ajouté"),
    ("Downloading…", "Descargando…", "Deskargatzen…", "Téléchargement…"),
    ("Stopping…", "Deteniendo…", "Gelditzen…", "Arrêt…"),
    ("Stopped", "Detenido", "Geldituta", "Arrêté"),
    ("Resuming…", "Reanudando…", "Berreking…", "Reprise…"),
    ("Resumed", "Reanudado", "Berrakibatuta", "Repris"),
    ("Cancelling…", "Cancelando…", "Bertatzen…", "Annulation…"),
    ("Cancelled", "Cancelado", "Bertatuta", "Annulé"),
    ("Pausing…", "Pausando…", "Pausatzen…", "Mise en pause…"),
    ("Paused", "Pausado", "Pausatuta", "En pause"),
    ("Removing…", "Eliminando…", "Ezabatzen…", "Suppression…"),
    ("Removed", "Eliminado", "Ezabatuta", "Supprimé"),
    ("Connecting…", "Conectando…", "Konektatzen…", "Connexion…"),
    ("Disconnecting…", "Desconectando…", "Deskonektatzen…", "Déconnexion…"),
    ("Refreshing…", "Actualizando…", "Freskatzen…", "Actualisation…"),
    ("Refreshed", "Actualizado", "Freskatuta", "Actualisé"),
    ("Error", "Error", "Errorea", "Erreur"),
    ("Error:", "Error:", "Errorea:", "Erreur :"),
    ("Passwords do not match.", "Las contraseñas no coinciden.", "Pasahitzak ez datoz bat.", "Les mots de passe ne correspondent pas."),
    ("Enter a web password between 1 and 256 characters.", "Introduce una contraseña web de 1 a 256 caracteres.", "Sartu 1 eta 256 karaktere arteko web pasahitza.", "Saisissez un mot de passe web de 1 à 256 caractères."),
    ("Choose a server.met file", "Elige un archivo server.met", "Aukeratu server.met fitxategia", "Choisissez un fichier server.met"),
    ("Choose a .torrent file", "Elige un archivo .torrent", "Aukeratu .torrent fitxategia", "Choisissez un fichier .torrent"),
    ("Use an ed2k:// link, a magnet: link or an http(s):// .torrent URL.", "Usa un enlace ed2k://, magnet: o una URL http(s):// de .torrent.", "Erabili ed2k://, magnet: edo http(s):// .torrent URLa.", "Utilisez un lien ed2k://, magnet: ou une URL http(s):// de .torrent."),
    ("Choose a valid .torrent file.", "Elige un archivo .torrent válido.", "Aukeratu baliozko .torrent fitxategia.", "Choisissez un fichier .torrent valide."),
    ("Enter a magnet link, a .torrent URL or a local .torrent path.", "Introduce un enlace magnet, una URL .torrent o una ruta local.", "Sartu magnet esteka, .torrent URLa edo tokiko bidea.", "Saisissez un lien magnet, une URL .torrent ou un chemin local."),
    ("View details of {name}", "Ver detalles de {name}", "Ikusi {name} xehetasunak", "Voir les détails de {name}"),
    ("Details", "Detalles", "Xehetasunak", "Détails"),
    ("Add", "Añadir", "Gehitu", "Ajouter"),
    ("Add by link", "Añadir por enlace", "Gehitu estekaren bidez", "Ajouter par lien"),
    ("Upload .torrent file", "Subir archivo .torrent", "Igo .torrent fitxategia", "Importer un fichier .torrent"),
    ("eDonkey link, magnet or .torrent URL", "Enlace eDonkey, magnet o URL .torrent", "eDonkey esteka, magnet edo .torrent URLa", "Lien eDonkey, magnet ou URL .torrent"),
    ("Torrent file (.torrent)", "Archivo torrent (.torrent)", "Torrent fitxategia (.torrent)", "Fichier torrent (.torrent)"),
    ("Upload torrent", "Subir torrent", "Igo torrenta", "Importer le torrent"),
    ("Upload", "Subir", "Igo", "Téléverser"),
    ("Downloads", "Descargas", "Deskargak", "Téléchargements"),
    ("Uploads", "Subidas", "Igoketak", "Téléversements"),
    ("Info", "Info", "Infoa", "Infos"),
    ("Name", "Nombre", "Izena", "Nom"),
    ("Network", "Red", "Sarea", "Réseau"),
    ("Size", "Tamaño", "Tamaina", "Taille"),
    ("Progress", "Progreso", "Aurrerapena", "Progression"),
    ("Speed", "Velocidad", "Abiadura", "Vitesse"),
    ("Peers", "Peers", "Peers", "Pairs"),
    ("Controls", "Controles", "Kontrolak", "Contrôles"),
    ("Peer / Torrent", "Peer / Torrent", "Peer / Torrent", "Pair / Torrent"),
    ("Uploaded", "Subido", "Igotakoa", "Envoyé"),
    ("File size", "Tamaño del archivo", "Fitxategi tamaina", "Taille du fichier"),
    ("Empty — add an eDonkey link or a torrent above.", "Vacío — añade arriba un enlace eDonkey o un torrent.", "Hutsik — gehitu goian eDonkey esteka edo torrent bat.", "Vide — ajoutez un lien eDonkey ou un torrent ci-dessus."),
    ("Empty — uploads appear here when peers request shared files.", "Vacío — las subidas aparecen aquí cuando otros peers piden archivos compartidos.", "Hutsik — igoerak hemen agertzen dira beste peers-ek fitxategi partekatuak eskatzean.", "Vide — les téléversements apparaissent ici lorsque des pairs demandent des fichiers partagés."),
    ("Active", "Activo", "Aktiboa", "Actif"),
    ("Complete", "Completado", "Osatuta", "Terminé"),
    ("Known sources", "Fuentes conocidas", "Iturri ezagunak", "Sources connues"),
    ("Retry pending", "Reintento pendiente", "Birsorketa zain", "Nouvel essai en attente"),
    ("Yes", "Sí", "Bai", "Oui"),
    ("No", "No", "Ez", "Non"),
    ("Hybrid seeding listener", "Listener de seeding híbrido", "Seeding entzule hibridoa", "Écouteur de partage hybride"),
    ("Listening", "Escuchando", "Entzuten", "À l'écoute"),
    ("Bind error", "Error de bind", "Bind errorea", "Erreur de liaison"),
    ("Disabled", "Desactivado", "Desaktibatuta", "Désactivé"),
    ("State", "Estado", "Egoera", "État"),
    ("Info hash", "Hash de información", "Informazio hash-a", "Hash d'information"),
    ("Finished", "Terminado", "Amaituta", "Terminé"),
    ("Client", "Cliente", "Bezeroa", "Client"),
    ("Fetched", "Recibido", "Jasota", "Reçu"),
    ("Torrent peers", "Peers del torrent", "Torrentaren peers", "Pairs du torrent"),
    ("BitTorrent diagnostics", "Diagnóstico BitTorrent", "BitTorrent diagnostikoa", "Diagnostic BitTorrent"),
    ("DHT", "DHT", "DHT", "DHT"),
    ("Enabled", "Activado", "Gaituta", "Activé"),
    ("DHT enabled", "DHT activado", "DHT gaituta", "DHT activé"),
    ("DHT disabled", "DHT desactivado", "DHT desaktibatuta", "DHT désactivé"),
    ("No trackers configured; peer discovery uses DHT.", "Sin trackers configurados; el descubrimiento de peers usa DHT.", "Trackerrik ez dago; peers aurkitzeko DHT erabiltzen da.", "Aucun tracker configuré ; la découverte des pairs utilise le DHT."),
    ("No trackers configured.", "Sin trackers configurados.", "Trackerrik ez dago.", "Aucun tracker configuré."),
    ("Tracker announces are disabled for this session.", "Los anuncios a trackers están desactivados en esta sesión.", "Tracker jakinarazpenak desaktibatuta daude saio honetan.", "Les annonces aux trackers sont désactivées pour cette session."),
    ("Checking trackers…", "Comprobando trackers…", "Trackerrak egiaztatzen…", "Vérification des trackers…"),
    ("Latency", "Latencia", "Latentzia", "Latence"),
    ("Interval", "Intervalo", "Tartea", "Intervalle"),
    ("Seeders", "Seeders", "Seeders", "Sources"),
    ("Leechers", "Leechers", "Leechers", "Paires"),
    ("Last check", "Última comprobación", "Azken egiaztapena", "Dernière vérification"),
    ("never", "nunca", "inoiz", "jamais"),
    ("{secs}s ago", "hace {secs}s", "duela {secs}s", "il y a {secs}s"),
    ("Cross-network matches", "Coincidencias entre redes", "Sareen arteko bikoteak", "Correspondances inter-réseaux"),
    ("Automatic search", "Búsqueda automática", "Bilaketa automatikoa", "Recherche automatique"),
    ("Searching matches automatically on eDonkey / Kad…", "Buscando coincidencias automáticamente en eDonkey / Kad…", "eDonkey / Kad-en bikoteak automatikoki bilatzen…", "Recherche automatique de correspondances sur eDonkey / Kad…"),
    ("This torrent cannot be matched automatically.", "Este torrent no se puede emparejar automáticamente.", "Torrent hau ezin da automatikoki parekatu.", "Ce torrent ne peut pas être mis en correspondance automatiquement."),
    ("No compatible matches.", "Sin coincidencias compatibles.", "Bikote bateragarririk ez.", "Aucune correspondance compatible."),
    ("No compatible candidates.", "Sin candidatos compatibles.", "Hautagai bateragarririk ez.", "Aucun candidat compatible."),
    ("Search matches", "Buscar coincidencias", "Bilatu bikoteak", "Chercher des correspondances"),
    ("Find eDonkey", "Buscar eDonkey", "Aurkitu eDonkey", "Rechercher sur eDonkey"),
    ("Find torrent", "Buscar torrent", "Aurkitu torrenta", "Rechercher un torrent"),
    ("Check trackers", "Comprobar trackers", "Egiaztatu trackerrak", "Vérifier les trackers"),
    ("Attach", "Adjuntar", "Erantsi", "Joindre"),
    ("High", "Alta", "Alta", "Élevée"),
    ("Medium", "Media", "Ertaina", "Moyenne"),
    ("Source", "Fuente", "Iturria", "Source"),
    ("Confidence", "Confianza", "Konfiantza", "Confiance"),
    ("Link", "Enlace", "Esteka", "Lien"),
    ("Action", "Acción", "Ekintza", "Action"),
    ("Attachable", "Adjuntable", "Erants daiteke", "Joignable"),
    ("Hash / eDonkey link", "Hash / enlace eDonkey", "Hash-a / eDonkey esteka", "Hash / lien eDonkey"),
    ("not attachable", "no adjuntable", "ez da eransgarria", "non joignable"),
    ("multi-file torrent not supported yet", "torrent multiarchivo aún no soportado", "fitxategi anitzeko torrenta ez da oraindik onartzen", "torrent multi-fichiers pas encore pris en charge"),
    ("Size ascending", "Tamaño ascendente", "Tamaina goranzkoa", "Taille croissante"),
    ("Size descending", "Tamaño descendente", "Tamaina beheranzkoa", "Taille décroissante"),
    ("Availability ascending", "Disponibilidad ascendente", "Erabilgarritasuna goranzkoa", "Disponibilité croissante"),
    ("Availability descending", "Disponibilidad descendente", "Erabilgarritasuna beheranzkoa", "Disponibilité décroissante"),
    ("Sort search results", "Ordenar resultados de búsqueda", "Ordenatu bilaketa emaitzak", "Trier les résultats de recherche"),
    ("Results per page", "Resultados por página", "Orrialdeko emaitzak", "Résultats par page"),
    ("Apply", "Aplicar", "Aplikatu", "Appliquer"),
    ("Searching eDonkey + Kad…", "Buscando en eDonkey + Kad…", "eDonkey + Kad bilatzen…", "Recherche sur eDonkey + Kad…"),
    ("eDonkey search error: {error}", "Error de búsqueda eDonkey: {error}", "eDonkey bilaketa errorea: {error}", "Erreur de recherche eDonkey : {error}"),
    ("Kad search error: {error}", "Error de búsqueda Kad: {error}", "Kad bilaketa errorea: {error}", "Erreur de recherche Kad : {error}"),
    ("Showing {start}–{end} of {total}", "Mostrando {start}–{end} de {total}", "{total}(e)tik {start}–{end} erakusten", "Affichage de {start}–{end} sur {total}"),
    ("Prev", "Anterior", "Aurrekoa", "Préc."),
    ("Next", "Siguiente", "Hurrengoa", "Suiv."),
    ("Search result pages", "Páginas de resultados", "Bilaketa emaitzen orriak", "Pages de résultats"),
    ("Candidates require exact size and a normalized-name match. Nothing is attached until you choose Attach.", "Los candidatos exigen tamaño exacto y nombre normalizado. Nada se adjunta hasta que elijas Adjuntar.", "Hautagaiek tamaina zehatza eta izen normalizatua behar dute. Ez da ezer erantsiko Adjuntar aukeratu arte.", "Les candidats exigent une taille exacte et un nom normalisé. Rien n'est joint avant de choisir Joindre."),
    ("Matching…", "Buscando coincidencias…", "Bikoteak bilatzen…", "Correspondances en cours…"),
    ("Last match query: {query}", "Última búsqueda: {query}", "Azken bilaketa: {query}", "Dernière recherche : {query}"),
    ("Match error: {error}", "Error de coincidencia: {error}", "Bikote errorea: {error}", "Erreur de correspondance : {error}"),
    ("Search eDonkey + Kad", "Buscar en eDonkey + Kad", "Bilatu eDonkey + Kad", "Rechercher sur eDonkey + Kad"),
    ("Runs eDonkey local + global server search and Kad keyword search together.", "Ejecuta juntas la búsqueda eDonkey local + global y la búsqueda por palabra clave de Kad.", "eDonkey bilaketa lokala + globala eta Kad gako-hitz bilaketa batera egiten ditu.", "Lance ensemble la recherche eDonkey locale + globale et la recherche par mot-clé Kad."),
    ("Kad is disabled. Start lphant-engine with --kad-port to use Kad search; eDonkey search still runs.", "Kad está desactivado. Inicia lphant-engine con --kad-port para usar Kad; la búsqueda eDonkey sigue funcionando.", "Kad desaktibatuta dago. Hasi lphant-engine --kad-portekin Kad erabiltzeko; eDonkey bilaketak funtzionatzen jarraitzen du.", "Kad est désactivé. Démarrez lphant-engine avec --kad-port pour utiliser Kad ; la recherche eDonkey reste active."),
    ("File name or keyword", "Nombre de archivo o palabra clave", "Fitxategi izena edo gako-hitza", "Nom de fichier ou mot-clé"),
    ("No results.", "Sin resultados.", "Emaitzarik ez.", "Aucun résultat."),
    ("Try a different file name or check that eDonkey/Kad are connected.", "Prueba otro nombre de archivo o comprueba que eDonkey/Kad estén conectados.", "Saiatu beste fitxategi izen batekin edo egiaztatu eDonkey/Kad konektatuta daudela.", "Essayez un autre nom de fichier ou vérifiez qu'eDonkey/Kad sont connectés."),
    ("Download", "Descargar", "Deskargatu", "Télécharger"),
    ("Sources", "Fuentes", "Iturriak", "Sources"),
    ("Hash", "Hash", "Hash", "Hash"),
    ("Connected", "Conectado", "Konektatuta", "Connecté"),
    ("Not Connected", "Sin conexión", "Konektatu gabe", "Non connecté"),
    ("Server", "Servidor", "Zerbitzaria", "Serveur"),
    ("Address", "Dirección", "Helbidea", "Adresse"),
    ("ID", "ID", "ID", "ID"),
    ("Client ID", "ID de cliente", "Bezero IDa", "ID client"),
    ("Reconnects", "Reconexiones", "Birkonexioak", "Reconnexions"),
    ("Last error", "Último error", "Azken errorea", "Dernière erreur"),
    ("HighID", "HighID", "HighID", "HighID"),
    ("LowID", "LowID", "LowID", "LowID"),
    ("Disconnect", "Desconectar", "Deskonektatu", "Déconnecter"),
    ("Refresh list", "Actualizar lista", "Freskatu zerrenda", "Actualiser la liste"),
    ("Connect to a server first", "Conéctate primero a un servidor", "Konektatu lehenik zerbitzari batera", "Connectez-vous d'abord à un serveur"),
    ("Idle", "Inactivo", "Inaktiboa", "Inactif"),
    ("Connect", "Conectar", "Konektatu", "Connecter"),
    ("No servers loaded yet. Load a server.met from URL or file above, or start with --server-met PATH.", "Aún no hay servidores cargados. Carga un server.met por URL o archivo arriba, o inicia con --server-met PATH.", "Oraindik ez dago zerbitzaririk kargatuta. Kargatu server.met URL edo fitxategitik goian, edo hasi --server-met PATH-rekin.", "Aucun serveur chargé. Chargez un server.met depuis une URL ou un fichier ci-dessus, ou démarrez avec --server-met PATH."),
    ("Load server list", "Cargar lista de servidores", "Kargatu zerbitzari zerrenda", "Charger la liste de serveurs"),
    ("server.met URI", "URI de server.met", "server.met URIa", "URI server.met"),
    ("Load from URL", "Cargar desde URL", "Kargatu URLtik", "Charger depuis une URL"),
    ("server.met file", "Archivo server.met", "server.met fitxategia", "Fichier server.met"),
    ("Load from File", "Cargar desde archivo", "Kargatu fitxategitik", "Charger depuis un fichier"),
    ("eDonkey servers", "Servidores eDonkey", "eDonkey zerbitzariak", "Serveurs eDonkey"),
    ("Export server.met", "Exportar server.met", "Esportatu server.met", "Exporter server.met"),
    ("Low", "Baja", "Baxua", "Faible"),
    ("Normal", "Normal", "Normala", "Normale"),
    ("VeryHigh", "Muy alta", "Oso altua", "Très élevée"),
    ("Auto", "Auto", "Auto", "Auto"),
    ("Priority for {name}", "Prioridad de {name}", "{name} lehentasuna", "Priorité de {name}"),
    ("Server connection", "Conexión al servidor", "Zerbitzari konexioa", "Connexion au serveur"),
    ("Runtime", "Ejecución", "Exekuzioa", "Exécution"),
    ("eDonkey ID", "ID de eDonkey", "eDonkey IDa", "ID eDonkey"),
    ("eDonkey Username", "Usuario de eDonkey", "eDonkey erabiltzailea", "Nom d'utilisateur eDonkey"),
    ("Kad ID", "ID de Kad", "Kad IDa", "ID Kad"),
    ("Kad IP", "IP de Kad", "Kad IPa", "IP Kad"),
    ("Total size", "Tamaño total", "Tamaina osoa", "Taille totale"),
    ("Shared files", "Archivos compartidos", "Partekatutako fitxategiak", "Fichiers partagés"),
    ("Shared folders", "Carpetas compartidas", "Partekatutako karpetak", "Dossiers partagés"),
    ("Not configured", "No configurado", "Ez dago konfiguratuta", "Non configuré"),
    ("No shared files yet. Completed downloads are shared automatically when an eDonkey service is running; change folders in Config → Files / Sharing.", "Aún no hay archivos compartidos. Las descargas completadas se comparten automáticamente con el servicio eDonkey activo; cambia las carpetas en Config → Archivos / Compartir.", "Oraindik ez dago partekatutako fitxategirik. Deskarga osatuak automatikoki partekatzen dira eDonkey zerbitzua aktibo dagoenean; aldatu karpetak Konfigurazioa → Fitxategiak / Partekatzea atalean.", "Aucun fichier partagé. Les téléchargements terminés sont partagés automatiquement lorsqu'un service eDonkey est actif ; modifiez les dossiers dans Configuration → Fichiers / Partage."),
    ("Priority", "Prioridad", "Lehentasuna", "Priorité"),
    ("Path", "Ruta", "Bidea", "Chemin"),
    ("Upload priority for {name}", "Prioridad de subida de {name}", "{name} igotze lehentasuna", "Priorité de téléversement de {name}"),
    ("Configuration", "Configuración", "Konfigurazioa", "Configuration"),
    ("Configuration sections", "Secciones de configuración", "Konfigurazio atalak", "Sections de configuration"),
    ("BitTorrent", "BitTorrent", "BitTorrent", "BitTorrent"),
    ("Files / Sharing", "Archivos / Compartir", "Fitxategiak / Partekatzea", "Fichiers / Partage"),
    ("Others", "Otros", "Beste batzuk", "Autres"),
    ("Read-only", "Solo lectura", "Irakurtzeko soilik", "Lecture seule"),
    ("No configuration values yet. Start lphant-engine with a config.xml or reload after saving changes.", "Aún no hay valores de configuración. Inicia lphant-engine con un config.xml o recarga tras guardar cambios.", "Oraindik ez dago konfigurazio baliorik. Hasi lphant-engine config.xml batekin edo birkargatu aldaketak gorde ondoren.", "Aucune valeur de configuration. Démarrez lphant-engine avec un config.xml ou rechargez après avoir enregistré."),
    ("Change web password", "Cambiar contraseña web", "Aldatu web pasahitza", "Changer le mot de passe web"),
    ("Set web password", "Establecer contraseña web", "Ezarri web pasahitza", "Définir le mot de passe web"),
    ("Change the password used to sign in to the web interface.", "Cambia la contraseña usada para iniciar sesión en la web.", "Aldatu web interfazean saioa hasteko erabiltzen den pasahitza.", "Modifiez le mot de passe utilisé pour vous connecter à l'interface web."),
    ("Set a password to protect access to the web interface.", "Establece una contraseña para proteger el acceso a la web.", "Ezarri pasahitz bat web interfazearen sarbidea babesteko.", "Définissez un mot de passe pour protéger l'accès à l'interface web."),
    ("New password", "Nueva contraseña", "Pasahitz berria", "Nouveau mot de passe"),
    ("Confirm password", "Confirmar contraseña", "Berretsi pasahitza", "Confirmer le mot de passe"),
    ("New web password", "Nueva contraseña web", "Web pasahitz berria", "Nouveau mot de passe web"),
    ("Confirm web password", "Confirmar contraseña web", "Berretsi web pasahitza", "Confirmer le mot de passe web"),
    ("Save", "Guardar", "Gorde", "Enregistrer"),
    ("connections", "conexiones", "konexioak", "connexions"),
    ("connections/file", "conexiones/archivo", "konexioak/fitxategi", "connexions/fichier"),
    ("sources", "fuentes", "iturriak", "sources"),
    ("files", "archivos", "fitxategiak", "fichiers"),
    ("fails", "fallos", "hutsegiteak", "échecs"),
    ("comma-separated list", "lista separada por comas", "komaz bereizitako zerrenda", "liste séparée par des virgules"),
    ("Max Sources Per File", "Máx. fuentes por archivo", "Gehienezko iturriak fitxategiko", "Sources max. par fichier"),
    ("Client Obfuscation Enabled", "Ofuscación de cliente activada", "Bezeroaren obfuskazioa gaituta", "Obfuscation client activée"),
    ("Max Download Rate", "Tasa máx. de descarga", "Gehienezko deskarga-tasa", "Débit max. de téléchargement"),
    ("eDonkey Username", "Usuario de eDonkey", "eDonkey erabiltzailea", "Nom d'utilisateur eDonkey"),
    ("Use Emule Protocol", "Usar protocolo eMule", "Erabili eMule protokoloa", "Utiliser le protocole eMule"),
    ("Server Met Uri", "URI de server.met", "server.met URIa", "URI server.met"),
    ("BitTorrent Listen Port", "Puerto de escucha BitTorrent", "BitTorrent entzute-portua", "Port d'écoute BitTorrent"),
    ("Hybrid Seeding Listen Port", "Puerto de escucha de seeding híbrido", "Seeding entzute-portu hibridoa", "Port d'écoute de partage hybride"),
    ("BT Max Connections Total", "Máx. conexiones BT totales", "BT gehienezko konexioak guztira", "Connexions BT max. totales"),
    ("Auto Reconnect Kad", "Reconexión automática de Kad", "Kad berriro konektatu automatikoki", "Reconnexion auto Kad"),
    ("Web Interface Enabled", "Interfaz web activada", "Web interfazea gaituta", "Interface web activée"),
    ("BT Autoadd Torrents", "Añadir torrents automáticamente", "Torrents automatikoki gehitu", "Ajout auto des torrents"),
    ("Compression Method", "Método de compresión", "Konpresio metodoa", "Méthode de compression"),
    ("Max Connections", "Máx. conexiones", "Gehienezko konexioak", "Connexions max."),
    ("BT Autostart Torrents", "Iniciar torrents automáticamente", "Torrents automatikoki abiarazi", "Démarrage auto des torrents"),
    ("Auto Reconnect", "Reconexión automática", "Berriro konektatu automatikoki", "Reconnexion automatique"),
    ("Language", "Idioma", "Hizkuntza", "Langue"),
    ("BT Copy To Incoming", "Copiar torrent a incoming", "Kopiatu torrenta incoming-era", "Copier le torrent vers incoming"),
    ("Allow View Shared", "Permitir ver compartidos", "Utzi partekatuak ikusten", "Autoriser voir partagés"),
    ("Kad ID", "ID de Kad", "Kad IDa", "ID Kad"),
    ("Max Upload Rate", "Tasa máx. de subida", "Gehienezko igo-tasa", "Débit max. de téléversement"),
    ("Max Server Fails", "Máx. fallos de servidor", "Gehienezko zerbitzari hutsegiteak", "Échecs serveur max."),
    ("Receive Message From Friend Only", "Recibir mensajes solo de amigos", "Mezuak lagunetatik bakarrik jaso", "Recevoir des messages des amis seulement"),
    ("BT Max Connections Per File", "Máx. conexiones BT por archivo", "BT gehienezko konexioak fitxategiko", "Connexions BT max. par fichier"),
    ("TCP Port", "Puerto TCP", "TCP portua", "Port TCP"),
    ("ICH Enabled", "ICH activado", "ICH gaituta", "ICH activé"),
    ("Download Server Met", "Descargar server.met", "Deskargatu server.met", "Télécharger server.met"),
    ("Queue Length", "Longitud de la cola", "Ilararen luzera", "Longueur de la file"),
    ("ID", "ID", "ID", "ID"),
    ("IP Filter Enabled", "Filtro IP activado", "IP iragazkia gaituta", "Filtre IP activé"),
    ("Auto Extend Search", "Ampliar búsqueda automáticamente", "Bilaketa automatikoki luzatu", "Étendre la recherche auto"),
    ("Kad IP", "IP de Kad", "Kad IPa", "IP Kad"),
    ("Client Obfuscation Requested", "Ofuscación de cliente solicitada", "Bezeroaren obfuskazioa eskatuta", "Obfuscation client demandée"),
    ("UDP Port", "Puerto UDP", "UDP portua", "Port UDP"),
    ("BT Seed Ratio", "Ratio de seeding BT", "BT seed ratioa", "Ratio de partage BT"),
    ("Message Filter", "Filtro de mensajes", "Mezu iragazkia", "Filtre de messages"),
    ("UPNP Enabled", "UPnP activado", "UPnP gaituta", "UPnP activé"),
    ("Web Interface Port", "Puerto de la interfaz web", "Web interfaze portua", "Port de l'interface web"),
    ("Server Obfuscation Enabled", "Ofuscación de servidor activada", "Zerbitzariaren obfuskazioa gaituta", "Obfuscation serveur activée"),
    ("Update Server List From Server", "Actualizar lista de servidores desde servidor", "Eguneratu zerbitzari zerrenda zerbitzaritik", "Mettre à jour la liste depuis le serveur"),
    ("Allow View Shared", "Permitir ver compartidos", "Utzi partekatuak ikusten", "Autoriser voir partagés"),
    ("Resume", "Reanudar", "Berrekin", "Reprendre"),
    ("Stop", "Detener", "Gelditu", "Arrêter"),
    ("Cancel", "Cancelar", "Bertatu", "Annuler"),
    ("Pause", "Pausar", "Pausatu", "Mettre en pause"),
    ("Remove", "Eliminar", "Ezabatu", "Supprimer"),
    ("Cancel download", "Cancelar descarga", "Bertatu deskarga", "Annuler le téléchargement"),
    ("Resume — completed", "Reanudar — completado", "Berrekin — osatuta", "Reprendre — terminé"),
    ("Resume — stopped", "Reanudar — detenido", "Berrekin — geldituta", "Reprendre — arrêté"),
    ("Resume — already active", "Reanudar — ya activo", "Berrekin — dagoeneko aktiboa", "Reprendre — déjà actif"),
    ("Stop — completed", "Detener — completado", "Gelditu — osatuta", "Arrêter — terminé"),
    ("Stop — already stopped", "Detener — ya detenido", "Gelditu — dagoeneko geldituta", "Arrêter — déjà arrêté"),
    ("Stop — active", "Detener — activo", "Gelditu — aktiboa", "Arrêter — actif"),
    ("Resume — paused", "Reanudar — pausado", "Berrekin — pausatuta", "Reprendre — en pause"),
    ("Pause — already paused", "Pausar — ya pausado", "Pausatu — dagoeneko pausatuta", "Mettre en pause — déjà en pause"),
    ("Pause — active", "Pausar — activo", "Pausatu — aktiboa", "Mettre en pause — actif"),
    ("Remove torrent", "Eliminar torrent", "Ezabatu torrenta", "Supprimer le torrent"),
    ("Cancel download \"{name}\"?", "¿Cancelar descarga \"{name}\"?", "Bertatu \"{name}\" deskarga?", "Annuler le téléchargement \"{name}\" ?"),
    ("Remove torrent \"{name}\"?", "¿Eliminar torrent \"{name}\"?", "Ezabatu \"{name}\" torrenta?", "Supprimer le torrent \"{name}\" ?"),
    ("Checking", "Comprobando", "Egiaztatzen", "Vérification"),
    ("Checking…", "Comprobando…", "Egiaztatzen…", "Vérification…"),
    ("Verifying existing files", "Verificando archivos existentes", "Lehendik dauden fitxategiak egiaztatzen", "Vérification des fichiers existants"),
    ("Seeding", "Sembrando", "Seed egiten", "Partage"),
    ("Uploading", "Subiendo", "Igotzen", "Téléversement"),
    ("Waiting", "Esperando", "Zain", "En attente"),
    ("bytes", "bytes", "byte", "octets"),
    ("downloading", "descargando", "deskargatzen", "téléchargement"),
    ("connected", "conectados", "konektatuta", "connectés"),
    ("outstanding", "pendientes", "zain", "en attente"),
    ("Last match query", "Última búsqueda", "Azken bilaketa", "Dernière recherche"),
    ("Match error", "Error de coincidencia", "Bikote errorea", "Erreur de correspondance"),
    ("eDonkey / Kad", "eDonkey / Kad", "eDonkey / Kad", "eDonkey / Kad"),
    ("Torrent", "Torrent", "Torrent", "Torrent"),
    ("Torrent file", "Archivo torrent", "Torrent fitxategia", "Fichier torrent"),
    ("eDonkey", "eDonkey", "eDonkey", "eDonkey"),
    ("Kad", "Kad", "Kad", "Kad"),
    ("Nobody", "Nadie", "Inor ez", "Personne"),
    ("Friends", "Amigos", "Lagunak", "Amis"),
    ("All", "Todos", "Guztiak", "Tous"),
    ("True", "Verdadero", "Egia", "Vrai"),
    ("False", "Falso", "Gezurra", "Faux"),
    ("Zip", "Zip", "Zip", "Zip"),
    ("GZip", "GZip", "GZip", "GZip"),
    ("Description", "Descripción", "Deskripzioa", "Description"),
    ("Ping", "Ping", "Ping", "Ping"),
    ("Users", "Usuarios", "Erabiltzaileak", "Utilisateurs"),
    ("Bytes uploaded", "Bytes subidos", "Igotako byteak", "Octets envoyés"),
    ("Requested file size", "Tamaño de archivo solicitado", "Eskatutako fitxategi tamaina", "Taille du fichier demandé"),
    ("Upload status", "Estado de subida", "Igoera egoera", "État du téléversement"),
    ("Shared Folders", "Carpetas compartidas", "Partekatutako karpetak", "Dossiers partagés"),
    ("Kad is disabled. Start lphant-engine with {flag} to use Kad search; eDonkey search still runs.", "Kad está desactivado. Inicia lphant-engine con {flag} para usar Kad; la búsqueda eDonkey sigue funcionando.", "Kad desaktibatuta dago. Hasi lphant-engine {flag}-rekin Kad erabiltzeko; eDonkey bilaketak funtzionatzen jarraitzen du.", "Kad est désactivé. Démarrez lphant-engine avec {flag} pour utiliser Kad ; la recherche eDonkey reste active."),
    ("No servers loaded yet. Load a server.met from URL or file above, or start with {flag}.", "Aún no hay servidores cargados. Carga un server.met por URL o archivo arriba, o inicia con {flag}.", "Oraindik ez dago zerbitzaririk kargatuta. Kargatu server.met URL edo fitxategitik goian, edo hasi {flag}-rekin.", "Aucun serveur chargé. Chargez un server.met depuis une URL ou un fichier ci-dessus, ou démarrez avec {flag}."),
    ("{downloading} downloading / {connected} connected", "{downloading} descargando / {connected} conectados", "{downloading} deskargatzen / {connected} konektatuta", "{downloading} en téléchargement / {connected} connectés"),
    ("{live} live peers ({seeders} seeders, {connecting} connecting, {queued} queued)", "{live} peers activos ({seeders} seeders, {connecting} conectando, {queued} en cola)", "{live} peers aktibo ({seeders} seeders, {connecting} konektatzen, {queued} ilaran)", "{live} pairs actifs ({seeders} sources, {connecting} en connexion, {queued} en file)"),
    ("bytes/s", "bytes/s", "byte/s", "octets/s"),
    ("{live} live ({seeders} seeders, {connecting} connecting, {queued} queued)", "{live} activos ({seeders} seeders, {connecting} conectando, {queued} en cola)", "{live} aktibo ({seeders} seeders, {connecting} konektatzen, {queued} ilaran)", "{live} actifs ({seeders} sources, {connecting} en connexion, {queued} en file)"),
];

static TRANSLATIONS: OnceLock<Vec<(&'static str, &'static str, &'static str, &'static str)>> =
    OnceLock::new();

fn table() -> &'static [Entry] {
    TRANSLATIONS.get_or_init(|| {
        let mut entries: Vec<Entry> = ENTRIES.to_vec();
        entries.sort_by_key(|entry| entry.0);
        entries.dedup_by_key(|entry| entry.0);
        entries
    })
}

pub fn tr(lang: Lang, key: &str) -> &str {
    if lang == Lang::En {
        return key;
    }
    match table().binary_search_by_key(&key, |entry| entry.0) {
        Ok(index) => {
            let entry = table()[index];
            match lang {
                Lang::En => entry.0,
                Lang::Es => entry.1,
                Lang::Eu => entry.2,
                Lang::Fr => entry.3,
            }
        }
        Err(_) => key,
    }
}

pub fn tr_fmt(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let mut text = tr(lang, key).to_string();
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

pub fn js_script(lang: Lang) -> String {
    let mut out = String::from("<script>");
    if lang == Lang::En {
        out.push_str("window.LPHANT_I18N={};window.tr=function(key){return key;};");
    } else {
        out.push_str("window.LPHANT_I18N={");
        for entry in table() {
            let translated = match lang {
                Lang::En => entry.0,
                Lang::Es => entry.1,
                Lang::Eu => entry.2,
                Lang::Fr => entry.3,
            };
            out.push_str(&format!(
                "\"{}\":\"{}\",",
                json_escape(entry.0),
                json_escape(translated)
            ));
        }
        out.push_str("};window.tr=function(key){return (window.LPHANT_I18N&&window.LPHANT_I18N[key])||key;};");
    }
    out.push_str("</script>");
    out
}

fn json_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_locale_has_translations() {
        for lang in [Lang::Es, Lang::Eu, Lang::Fr] {
            for entry in table() {
                let translated = match lang {
                    Lang::En => entry.0,
                    Lang::Es => entry.1,
                    Lang::Eu => entry.2,
                    Lang::Fr => entry.3,
                };
                assert!(
                    !translated.trim().is_empty(),
                    "empty translation for {:?} {:?}",
                    lang,
                    entry.0
                );
            }
        }
    }

    #[test]
    fn parses_config_language_codes_and_falls_back_to_english() {
        assert_eq!(Lang::from_config(Some("en-US")), Lang::En);
        assert_eq!(Lang::from_config(Some("es-ES")), Lang::Es);
        assert_eq!(Lang::from_config(Some("eu-ES")), Lang::Eu);
        assert_eq!(Lang::from_config(Some("fr-FR")), Lang::Fr);
        assert_eq!(Lang::from_config(Some("de-DE")), Lang::En);
        assert_eq!(Lang::from_config(None), Lang::En);
    }
}
