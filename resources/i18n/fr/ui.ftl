### status: draft
### Brouillon traduit automatiquement ; doit être relu par une personne de langue maternelle française.

### Application

app-title = Logic Analyzer

### État et résultats de la capture

status-idle = Prêt
status-capturing = Capture en cours
status-saving = Enregistrement
status-loading = Chargement
status-cropping = Suppression des données
status-closing = Fermeture
status-memory = { $used } / { $limit }
end-reason-completed = Capture terminée
end-reason-stopped = Arrêtée par vous
end-reason-memory-limit = Limite de mémoire atteinte
end-reason-disconnected = Appareil déconnecté
end-reason-device-error = Erreur de l'appareil
end-reason-samples-lost = Terminée avec des échantillons perdus
end-reason-loaded = Chargée depuis un fichier
notice-device-removed = L'appareil sélectionné « { $text } » n'est plus disponible ; l'appareil par défaut a été sélectionné.

### Menus

menu-file = Fichier
menu-file-new = Nouvelle capture
menu-file-close-tab = Fermer l'onglet
menu-file-quit = Quitter
menu-capture = Capture
menu-capture-start = Démarrer
menu-capture-stop = Arrêter
menu-capture-restart-device = Redémarrer l'appareil
menu-capture-bootloader = Redémarrer en bootloader
menu-capture-keep = Garder dans un nouvel onglet

### Barre d'outils, vue et boîtes de dialogue

toolbar-device = Appareil
toolbar-rate = Fréquence d'échantillonnage (Hz)
toolbar-rate-choice = Fréquence d'échantillonnage
toolbar-seed = Graine
toolbar-seed-random = aléatoire
toolbar-profile = Signal
profile-sparse = Clairsemé
profile-normal = Normal
profile-dense = Dense
toolbar-start = Démarrer
toolbar-stop = Arrêter
status-simulated = Simulé
status-incomplete = Incomplète
status-unsaved = Modifications non enregistrées
view-no-capture = Aucune capture pour le moment. Choisissez un appareil et appuyez sur Démarrer.
view-empty = La capture ne contient aucun échantillon.
view-cannot-draw = Les signaux ne peuvent pas être dessinés.
channel-default = Canal { $number }
# The short mark of the lane of a virtual channel that is too low for its identifier under the name.
lane-virtual = virt
dialog-unsaved-title = Capture non enregistrée
dialog-unsaved-body = La capture n'a pas été enregistrée. Que souhaitez-vous en faire ?
dialog-save = Enregistrer
dialog-discard = Abandonner
dialog-cancel = Annuler

### Affichage et canaux

menu-view = Affichage
menu-view-zoom-in = Zoom avant
menu-view-zoom-out = Zoom arrière
menu-view-fit = Tout afficher
menu-view-start = Aller au début
menu-view-end = Aller à la fin
menu-view-pan-left = Défiler à gauche
menu-view-pan-right = Défiler à droite
menu-view-page-left = Page précédente
menu-view-page-right = Page suivante
menu-capture-follow = Suivre les dernières données
channel-reset = Réinitialiser

### Messages

notice-dismiss = Fermer
notice-dismiss-all = Tout fermer
notice-log = Afficher le dossier du journal
notice-list = Messages
menu-help = Aide
menu-help-log = Afficher le dossier du journal

### Repères et mesures

menu-markers = Repères
menu-markers-place-single = Placer un repère simple
menu-markers-place-pair = Placer un repère double
menu-markers-cancel = Annuler le placement
menu-markers-previous = Repère précédent
menu-markers-next = Repère suivant
menu-markers-remove = Supprimer le repère
menu-markers-remove-all = Supprimer tous les repères
menu-markers-snap = Aimanter aux transitions
panel-markers = Repères
marker-single-add = Repère simple
marker-pair-add = Repère double
marker-empty = Aucun repère. Utilisez les boutons ci-dessus pour en ajouter un.
marker-placing-single = Cliquez pour placer le repère. Échap annule.
marker-placing-pair-first = Cliquez pour placer la première extrémité de la paire. Échap annule.
marker-placing-pair-second = Cliquez pour placer la seconde extrémité. Échap annule.
marker-zoomed-in = Zoom avant pour trouver le front. La vue revient après un clic ou avec Échap.
marker-limit = La limite de 64 repères est atteinte. Supprimez-en un pour en ajouter un autre.
marker-delete = Supprimer
marker-comment = Commentaire
marker-make-pair = Former une paire
marker-join-hint = Cliquez sur le second marqueur simple. Échap annule.
marker-action-origin = Compter le temps à partir d'ici
marker-action-origin-reset = Le temps compte depuis le début
marker-action-cut-left = Supprimer les données à gauche
marker-action-cut-right = Supprimer les données à droite
marker-action-scroll = Y aller
marker-action-trim = Réduire à la paire
marker-action-fit = Ajuster la vue à la paire
marker-action-split = Convertir en deux repères simples
marker-cut-disabled-running = Impossible pendant une acquisition
marker-cut-disabled-nothing = Il n'y a rien à supprimer de ce côté
marker-cut-pair-removed = Les paires dont il ne restait qu'une extrémité ont été supprimées : { $text }.
dialog-crop-title = Supprimer des données ?
dialog-crop-left-body = Les données à gauche du repère seront supprimées : { $lost } ({ $percent } %). Il restera { $kept }. Cette action est irréversible.
dialog-crop-right-body = Les données à droite du repère seront supprimées : { $lost } ({ $percent } %). Il restera { $kept }. Cette action est irréversible.
dialog-crop-pair-body = Seules les données entre les extrémités de la paire seront conservées : { $kept }. { $lost } ({ $percent } %) seront supprimées. Cette action est irréversible.
dialog-crop-confirm = Supprimer
dialog-cropping = Suppression des données
marker-colour-0 = Rouge
marker-colour-1 = Ambre
marker-colour-2 = Vert
marker-colour-3 = Sarcelle
marker-colour-4 = Bleu
marker-colour-5 = Violet
marker-colour-6 = Rose
marker-colour-7 = Gris
panel-capture = Capture
panel-view-capture = Réglages de la capture
panel-view-decoders = Décodeurs
panel-view-markers = Marqueurs et mesures
capture-length-seconds = Durée (secondes)
capture-length-samples = Échantillons : { $count }
capture-length-invalid = Saisissez la durée en secondes, par exemple 2,5.
capture-length-decimals = Au plus neuf chiffres après la virgule.
capture-length-small = C'est moins d'un échantillon à cette fréquence d'échantillonnage.
capture-length-large = C'est plus long qu'une capture ne peut l'être.
capture-length-no-rate = Réglez d'abord la fréquence d'échantillonnage.
# Le déclenchement d'une acquisition (affiché si l'appareil en a un).
trigger-type = Déclenchement
trigger-none = Sans déclenchement
trigger-level-low = Niveau : bas
trigger-level-high = Niveau : haut
trigger-rising = Front montant
trigger-falling = Front descendant
trigger-any = N'importe quel front
trigger-pattern = Motif
trigger-fast-pattern = Motif rapide
trigger-channel = Voie de déclenchement (première voie d'un motif)
trigger-pattern-levels = Niveaux du motif, première voie d'abord (0 ou 1)
capture-pre-trigger = Échantillons avant le déclenchement
capture-after-trigger = Échantillons après le déclenchement : { $count }
capture-bursts = Rafales (0 pour une acquisition)
# Chaînes de cartes qui acquièrent ensemble (affiché quand une carte chaînable est branchée).
chain-title = Chaînes de cartes
chain-help = Des cartes reliées entre elles acquièrent comme un seul appareil. Choisissez les cartes dans l'ordre ; la première est la maître.
chain-name = Nom de la chaîne
chain-create = Créer la chaîne
chain-remove = Retirer
chain-shift = Décalage
chain-master = Maître
chain-slave = Esclave
chain-no-boards = Aucune carte chaînable n'est libre.
chain-board-missing = (non branchée)
capture-channels = Canaux à enregistrer
capture-channels-all = Tous
capture-channels-none = Aucun
capture-no-channel = Aucun canal choisi : choisissez-en au moins un pour démarrer.

### Fichiers de session

menu-file-open = Ouvrir…
menu-file-save = Enregistrer
menu-file-save-as = Enregistrer sous…
menu-file-recent = Fichiers récents
menu-file-recent-empty = Aucun fichier récent
menu-file-recent-missing = (introuvable)
menu-file-recent-remove-missing = Retirer les entrées indisponibles
menu-file-recent-clear = Vider la liste
dialog-saving = Enregistrement de la session…
dialog-opening = Ouverture de la session…
dialog-open-title = Ouvrir une session
dialog-save-title = Enregistrer la session
dialog-filter-session = Sessions de l’analyseur logique
title-untitled = Capture sans titre
notice-view-newer = Les réglages d’affichage de ce fichier viennent d’une version plus récente et n’ont pas été appliqués. Ils restent tels quels dans le fichier.

### Paramètres et à propos

menu-file-settings = Paramètres…
menu-view-scale-up = Interface plus grande
menu-view-next-tab = Onglet suivant
menu-view-previous-tab = Onglet précédent
menu-view-scale-down = Interface plus petite
menu-view-sample-marks = Afficher les points de mesure
menu-help-about = À propos
settings-title = Paramètres
settings-unsaved-title = Capture non enregistrée
settings-remember-choice = Mémoriser mon choix
settings-language = Langue
settings-theme = Thème
theme-system = Suivre le système
theme-light = Clair
theme-dark = Sombre
theme-high-contrast = Contraste élevé
settings-scale = Échelle de l’interface
settings-memory = Limite de mémoire d’une capture
settings-memory-unit = Mio
settings-memory-note = S’applique à la prochaine capture.
settings-memory-invalid = Saisissez un nombre entier de Mio entre { $min } et { $max }.
dialog-close = Fermer
about-title = À propos
about-body = Logic Analyzer { $version }. Enregistre des signaux numériques et les affiche sur une ligne de temps ; un appareil simulé permet de l’essayer sans matériel.
about-license = Logiciel libre sous licence GNU General Public License, version 3.

### Decoders: the sample decoder
decoder-sample-clocked-bits-name = Bits cadencés
decoder-sample-clocked-bits-description = Lit des bits sur une ligne de données aux fronts d'une ligne d'horloge et les regroupe en octets. Un décodeur d'exemple qui montre ce que les décodeurs peuvent faire.
decoder-sample-clocked-bits-signal-clock = Horloge
decoder-sample-clocked-bits-signal-data = Données
decoder-sample-clocked-bits-option-clock_edge = Front d'horloge
decoder-sample-clocked-bits-choice-clock_edge-rising = Montant
decoder-sample-clocked-bits-choice-clock_edge-falling = Descendant
decoder-sample-clocked-bits-option-bit_order = Ordre des bits
decoder-sample-clocked-bits-choice-bit_order-msb = Bit de poids fort d'abord
decoder-sample-clocked-bits-choice-bit_order-lsb = Bit de poids faible d'abord
decoder-sample-clocked-bits-option-bits = Bits par octet
decoder-sample-clocked-bits-option-idle = Limite d'inactivité (échantillons)
ann-sample-clocked-bits-byte = Octet { $value }
ann-sample-clocked-bits-bit = Bit { $value }
ann-sample-clocked-bits-incomplete = Octet incomplet : { $value } bits
ann-sample-clocked-bits-gap = Des échantillons ont été perdus ici

### Decoders: I2C
decoder-i2c-name = I2C
decoder-i2c-description = Lit le bus I2C (deux fils, horloge et données) : l'adresse, les octets et les acquittements de chaque transaction.
decoder-i2c-signal-scl = Horloge (SCL)
decoder-i2c-signal-sda = Données (SDA)
decoder-i2c-option-address = Notation de l'adresse
decoder-i2c-choice-address-addr7 = Adresse sur 7 bits (sans le bit de direction)
decoder-i2c-choice-address-addr8 = Valeur sur 8 bits (avec le bit de direction)
decoder-i2c-option-radix = Base numérique
decoder-i2c-choice-radix-hex = Hexadécimal
decoder-i2c-choice-radix-dec = Décimal
decoder-i2c-choice-radix-bin = Binaire
ann-i2c-start = Démarrage
ann-i2c-repeated-start = Redémarrage
ann-i2c-stop = Arrêt
ann-i2c-transaction-write = Écriture vers { $value }
ann-i2c-transaction-read = Lecture depuis { $value }
ann-i2c-transaction-write-long = Écriture vers { $value } : { $second }
ann-i2c-transaction-read-long = Lecture depuis { $value } : { $second }
ann-i2c-address-write = Adresse { $value } (écriture)
ann-i2c-address-read = Adresse { $value } (lecture)
ann-i2c-data = Données { $value }
ann-i2c-ack = ACK
ann-i2c-nak = NAK
ann-i2c-incomplete = Transaction incomplète
ann-i2c-error-byte-cut = Octet interrompu après { $value } bits
ann-i2c-error-address-nak = Adresse { $value } non acquittée
ann-i2c-error-data-nak = Données { $value } non acquittées
ann-i2c-error-empty = Transaction vide : aucune adresse
ann-i2c-error-gap = Des échantillons ont été perdus ici

decoder-spi-name = SPI
decoder-spi-description = Lit le bus SPI (horloge, validation et une ou deux lignes de données) : les trames et les mots de chaque transfert, avec la valeur de chaque ligne de données.
decoder-spi-signal-mosi = Sortie de données (MOSI, facultatif)
decoder-spi-signal-miso = Entrée de données (MISO, facultatif)
decoder-spi-signal-clk = Horloge (SCLK)
decoder-spi-signal-enable = Validation (sélection de puce, facultatif)
decoder-spi-option-order = Ordre des bits
decoder-spi-option-bits = Bits par mot (1 à 64)
decoder-spi-option-cpol = Polarité de l’horloge (CPOL)
decoder-spi-option-cpha = Phase de l’horloge (CPHA)
decoder-spi-option-enable-active = Ligne de validation
decoder-spi-choice-order-msb = Bit de poids fort en premier
decoder-spi-choice-order-lsb = Bit de poids faible en premier
decoder-spi-choice-cpol-0 = CPOL = 0 : l’horloge est basse au repos
decoder-spi-choice-cpol-1 = CPOL = 1 : l’horloge est haute au repos
decoder-spi-choice-cpha-0 = CPHA = 0 : données lues au premier front d’horloge
decoder-spi-choice-cpha-1 = CPHA = 1 : données lues au second front d’horloge
decoder-spi-choice-enable-active-low = Actif au niveau bas
decoder-spi-choice-enable-active-high = Actif au niveau haut
ann-spi-word-mosi-full = MOSI: { $value }
ann-spi-word-mosi = { $value }
ann-spi-word-mosi-bare = { $second }
ann-spi-word-miso-full = MISO: { $value }
ann-spi-word-miso = { $value }
ann-spi-word-miso-bare = { $second }
ann-spi-word-incomplete = Mot incomplet : { $second } bits ({ $value })
ann-spi-error-clock-not-idle-low = L’horloge n’était pas basse (son niveau de repos) au début de la trame
ann-spi-error-clock-not-idle-high = L’horloge n’était pas haute (son niveau de repos) au début de la trame
ann-spi-error-gap = Des échantillons ont été perdus ici
ann-spi-enable-start = Début de trame
ann-spi-enable-end = Fin de trame
ann-spi-clock-sample = Bit lu

decoder-uart-name = UART
decoder-uart-description = Lit une ligne série (un fil, sans horloge) : les trames de bit de départ, données, parité et bits d’arrêt à la vitesse indiquée, avec l’octet de chacune.
decoder-uart-signal-line = Ligne
decoder-uart-option-baud = Débit (bauds)
decoder-uart-option-data-bits = Bits de données (5 à 9)
decoder-uart-option-parity = Parité
decoder-uart-option-stop-bits = Bits d’arrêt
decoder-uart-option-order = Ordre des bits
decoder-uart-option-invert = Signal inversé
decoder-uart-option-mode = Mode
decoder-uart-choice-parity-none = Aucune
decoder-uart-choice-parity-even = Paire
decoder-uart-choice-parity-odd = Impaire
decoder-uart-choice-parity-mark = Marque (toujours 1)
decoder-uart-choice-parity-space = Espace (toujours 0)
decoder-uart-choice-stop-1 = 1 bit d’arrêt
decoder-uart-choice-stop-1-5 = 1,5 bit d’arrêt
decoder-uart-choice-stop-2 = 2 bits d’arrêt
decoder-uart-choice-order-lsb = Bit de poids faible en premier
decoder-uart-choice-order-msb = Bit de poids fort en premier
decoder-uart-choice-mode-normal = Normal
decoder-uart-choice-mode-address-msb0 = Adresse quand le bit de poids fort est 0
decoder-uart-choice-mode-address-msb1 = Adresse quand le bit de poids fort est 1
ann-uart-char-full = { $value } { $third }
ann-uart-char = { $value }
ann-uart-char-bare = { $second }
ann-uart-byte-full = { $value }
ann-uart-byte = { $value }
ann-uart-byte-bare = { $second }
ann-uart-address-full = Adresse { $value }
ann-uart-address = { $value }
ann-uart-address-bare = { $second }
ann-uart-data-full = Données { $value }
ann-uart-data = { $value }
ann-uart-data-bare = { $second }
ann-uart-break = Break
ann-uart-incomplete = Trame incomplète
ann-uart-error-parity = Erreur de parité
ann-uart-error-framing = Erreur de trame
ann-uart-error-baud-too-high = Le débit est trop élevé pour la fréquence d’échantillonnage de la capture
ann-uart-error-gap = Des échantillons ont été perdus ici
ann-uart-start = Départ
ann-uart-bit-read = Bit lu
decoder-modbus-name = Modbus RTU
decoder-modbus-description = Lit les résultats d'un ou deux décodeurs UART : la ligne du maître (requêtes) et celle de l'esclave (réponses). Découpe les octets en messages aux silences du protocole, vérifie le CRC, associe requêtes et réponses et lit les données des fonctions courantes.
decoder-modbus-input-tx = Ligne du maître (décodeur TX)
decoder-modbus-input-rx = Ligne de l'esclave (décodeur RX)
decoder-modbus-option-silence-us = Silence entre messages (µs, 0 = automatique)
decoder-modbus-option-check = Vérifier la valeur de contrôle
decoder-modbus-option-registers = Affichage des registres
decoder-modbus-choice-registers-hex = Hexadécimal
decoder-modbus-choice-registers-dec = Décimal
ann-modbus-req-3-full = { $value }: Lire les registres de maintien, { $third } depuis { $second }
ann-modbus-req-3 = Lire les registres de maintien
ann-modbus-req-3-bare = { $value } · F03
ann-modbus-rsp-3-full = { $value }: { $second } registres: { $third }
ann-modbus-rsp-3 = Lire les registres de maintien
ann-modbus-rsp-3-bare = { $value } · F03
ann-modbus-req-1-full = { $value }: Lire les bobines, { $third } depuis { $second }
ann-modbus-req-1 = Lire les bobines
ann-modbus-req-1-bare = { $value } · F01
ann-modbus-req-2-full = { $value }: Lire les entrées discrètes, { $third } depuis { $second }
ann-modbus-req-2 = Lire les entrées discrètes
ann-modbus-req-2-bare = { $value } · F02
ann-modbus-req-4-full = { $value }: Lire les registres d'entrée, { $third } depuis { $second }
ann-modbus-req-4 = Lire les registres d'entrée
ann-modbus-req-4-bare = { $value } · F04
ann-modbus-req-5-full = { $value }: Écrire une bobine { $second } = { $third }
ann-modbus-req-5 = Écrire une bobine
ann-modbus-req-5-bare = { $value } · F05
ann-modbus-req-6-full = { $value }: Écrire un registre { $second } = { $third }
ann-modbus-req-6 = Écrire un registre
ann-modbus-req-6-bare = { $value } · F06
ann-modbus-req-15-full = { $value }: Écrire plusieurs bobines, { $third } depuis { $second }
ann-modbus-req-15 = Écrire plusieurs bobines
ann-modbus-req-15-bare = { $value } · F15
ann-modbus-req-16-full = { $value }: Écrire plusieurs registres, { $third } depuis { $second }
ann-modbus-req-16 = Écrire plusieurs registres
ann-modbus-req-16-bare = { $value } · F16
ann-modbus-req-22-full = { $value }: Écrire un registre avec masque { $second }, masques { $third }
ann-modbus-req-22 = Écrire un registre avec masque
ann-modbus-req-22-bare = { $value } · F22
ann-modbus-req-23-full = { $value }: Lire/écrire plusieurs registres: lecture { $second }, écriture { $third }
ann-modbus-req-23 = Lire/écrire plusieurs registres
ann-modbus-req-23-bare = { $value } · F23
ann-modbus-req-43-full = { $value }: Lire l'identification de l'appareil, catégorie { $second }, depuis l'objet { $third }
ann-modbus-req-43 = Lire l'identification de l'appareil
ann-modbus-req-43-bare = { $value } · F43
ann-modbus-rsp-1-full = { $value }: { $second } octets (bobines): { $third }
ann-modbus-rsp-1 = Lire les bobines
ann-modbus-rsp-1-bare = { $value } · F01
ann-modbus-rsp-2-full = { $value }: { $second } octets (entrées): { $third }
ann-modbus-rsp-2 = Lire les entrées discrètes
ann-modbus-rsp-2-bare = { $value } · F02
ann-modbus-rsp-4-full = { $value }: { $second } registres: { $third }
ann-modbus-rsp-4 = Lire les registres d'entrée
ann-modbus-rsp-4-bare = { $value } · F04
ann-modbus-rsp-5-full = { $value }: Écrire une bobine { $second }: { $third }
ann-modbus-rsp-5 = Écrire une bobine
ann-modbus-rsp-5-bare = { $value } · F05
ann-modbus-rsp-6-full = { $value }: Écrire un registre { $second }: { $third }
ann-modbus-rsp-6 = Écrire un registre
ann-modbus-rsp-6-bare = { $value } · F06
ann-modbus-rsp-15-full = { $value }: Écrire plusieurs bobines depuis { $second }: { $third }
ann-modbus-rsp-15 = Écrire plusieurs bobines
ann-modbus-rsp-15-bare = { $value } · F15
ann-modbus-rsp-16-full = { $value }: Écrire plusieurs registres depuis { $second }: { $third }
ann-modbus-rsp-16 = Écrire plusieurs registres
ann-modbus-rsp-16-bare = { $value } · F16
ann-modbus-rsp-22-full = { $value }: Écrire un registre avec masque { $second }: { $third }
ann-modbus-rsp-22 = Écrire un registre avec masque
ann-modbus-rsp-22-bare = { $value } · F22
ann-modbus-rsp-23-full = { $value }: { $second } registres: { $third }
ann-modbus-rsp-23 = Lire/écrire plusieurs registres
ann-modbus-rsp-23-bare = { $value } · F23
ann-modbus-rsp-43-full = { $value }: Lire l'identification de l'appareil: { $second } objets, niveau de conformité { $third }
ann-modbus-rsp-43 = Lire l'identification de l'appareil
ann-modbus-rsp-43-bare = { $value } · F43
ann-modbus-fn-other-full = { $value }: Fonction { $second }, { $third } octets
ann-modbus-fn-other = Fonction { $second }
ann-modbus-fn-other-bare = { $value } · { $second }
ann-modbus-exception-1-full = { $value }: Fonction { $second } en échec: Fonction illégale
ann-modbus-exception-1 = Fonction illégale
ann-modbus-exception-1-bare = { $value } · { $third }
ann-modbus-exception-2-full = { $value }: Fonction { $second } en échec: Adresse de données illégale
ann-modbus-exception-2 = Adresse de données illégale
ann-modbus-exception-2-bare = { $value } · { $third }
ann-modbus-exception-3-full = { $value }: Fonction { $second } en échec: Valeur de données illégale
ann-modbus-exception-3 = Valeur de données illégale
ann-modbus-exception-3-bare = { $value } · { $third }
ann-modbus-exception-4-full = { $value }: Fonction { $second } en échec: Défaillance de l'appareil
ann-modbus-exception-4 = Défaillance de l'appareil
ann-modbus-exception-4-bare = { $value } · { $third }
ann-modbus-exception-5-full = { $value }: Fonction { $second } en échec: Acquittement
ann-modbus-exception-5 = Acquittement
ann-modbus-exception-5-bare = { $value } · { $third }
ann-modbus-exception-6-full = { $value }: Fonction { $second } en échec: Appareil occupé
ann-modbus-exception-6 = Appareil occupé
ann-modbus-exception-6-bare = { $value } · { $third }
ann-modbus-exception-8-full = { $value }: Fonction { $second } en échec: Erreur de parité mémoire
ann-modbus-exception-8 = Erreur de parité mémoire
ann-modbus-exception-8-bare = { $value } · { $third }
ann-modbus-exception-10-full = { $value }: Fonction { $second } en échec: Passerelle indisponible
ann-modbus-exception-10 = Passerelle indisponible
ann-modbus-exception-10-bare = { $value } · { $third }
ann-modbus-exception-11-full = { $value }: Fonction { $second } en échec: Cible de la passerelle sans réponse
ann-modbus-exception-11 = Cible de la passerelle sans réponse
ann-modbus-exception-11-bare = { $value } · { $third }
ann-modbus-exception-other-full = { $value }: Fonction { $second } en échec: Exception { $third }
ann-modbus-exception-other = Exception { $third }
ann-modbus-exception-other-bare = { $value } · { $third }
ann-modbus-short-full = { $value } octets: trop court
ann-modbus-short = Trop court
ann-modbus-short-bare = { $value }
ann-modbus-long = Plus de 256 octets
ann-modbus-incomplete = Message incomplet
ann-modbus-error-crc = Valeur de contrôle { $value }, attendue { $second }
ann-modbus-error-line = Octet endommagé sur la ligne
ann-modbus-error-mismatch = La réponse ne correspond pas à la requête
ann-modbus-error-no-answer = Pas de réponse
ann-modbus-error-not-bytes = La trame ne fait pas 8 bits
ann-modbus-error-bad-layout = Les données ne correspondent pas à la fonction

### Decoders: menu, panel and the selected annotation
menu-decoders = Décodeurs
menu-decoders-add = Ajouter un décodeur
menu-decoders-previous = Annotation précédente
menu-decoders-next = Annotation suivante
menu-decoders-goto = Aller à l'annotation sélectionnée
panel-decoders = Décodeurs
decoders-add = Ajouter un décodeur
decoders-empty = Aucun décodeur pour l'instant. Ajoutez-en un pour voir ce que disent les signaux.
decoders-need-capture = Capturez ou ouvrez d'abord des signaux.
decoder-state-waiting = En attente
decoder-state-running = En cours
decoder-state-finished = Terminé
decoder-state-cancelled = Annulé
decoder-state-failed = Échec
decoder-needs-channels = Choisissez les canaux pour lancer le décodage.
decoder-needs-inputs = Choisissez les décodeurs à lire pour lancer le décodage.
decoder-input-none = — aucun —
decoder-channel-none = (aucun)
decoder-channel-unavailable = { $name } (non enregistré)
decoder-channel-group-constants = Constantes
decoder-channel-group-physical = Canaux
decoder-channel-group-instance = { $name } · { $prefix }
channel-picker-unassigned = non attribué
channel-picker-filter = Tapez pour filtrer
channel-picker-pick = Choisir une piste dans la vue des signaux (Échap annule)
decoder-bus-remove-line = Retirer la dernière ligne
decoder-bus-fill-following = Remplir avec les canaux suivants
decoder-bus-fill-names = Remplir par noms
channel-picker-no-match = Aucun canal ne correspond
channel-picker-used-by = utilisé par { $name }
channel-picker-recognised = trouvé par son nom
decoder-channels-unrecorded = Un canal de ce décodeur n'est pas enregistré, le décodeur ne s'exécute donc pas.
decoder-annotations = Annotations : { $number }
decoder-incomplete = Résultats incomplets

### Decoders: the simulation of signals that are valid for a decoder
decoder-generator-errors = Introduire volontairement des erreurs dans les signaux simulés
decoder-generator-rate = Environ un octet sur autant est interrompu

### Decoders: running, cancelling and the memory limit
decoder-cancel = Annuler
# The button in the header of a decoder that opens the list of the channels it publishes.
settings-decoder-memory = Limite de mémoire des résultats des décodeurs
settings-decoder-memory-note = Partagée par tous les décodeurs. S'applique au prochain passage.

### Decoders: stacking
decoder-source = Lit depuis
decoder-source-capture = La capture
dialog-remove-decoder-title = Supprimer le décodeur
dialog-remove-decoder-body = D'autres décodeurs lisent depuis celui-ci. Le supprimer les supprime aussi. La capture n'est pas affectée.
dialog-remove-decoder-confirm = Tout supprimer

### Decoders: saving and opening
notice-decoders-newer = Ce fichier contient des décodeurs d'une version plus récente de l'application. Ils sont conservés tels quels et ne sont pas affichés ; la capture s'ouvre normalement.
notice-layout-newer = Ce fichier contient des hauteurs de signaux enregistrées par une version plus récente de l'application. Elles sont conservées telles quelles et non affichées ; la capture s'ouvre avec des hauteurs automatiques.
notice-virtual-lanes-newer = Les canaux virtuels affichés dans ce fichier proviennent d'une version plus récente et ne sont pas affichés. Ils restent tels quels dans le fichier.
notice-virtual-lanes-dropped = Canaux virtuels affichés dont le décodeur ou le canal manque dans ce fichier : { $text }. Ils ne sont pas affichés.
notice-buses-newer = Les bus de ce fichier proviennent d'une version plus récente et ne sont pas affichés. Ils restent tels quels dans le fichier.
notice-buses-changed = Bus qui n'ont pas pu être restaurés tels qu'enregistrés : { $text }. Leurs lignes manquantes ont été retirées, et un bus que les noms des voies ne forment plus, ou qui garde moins de deux lignes, a été dissocié.
notice-buses-decoder-removed = Le décodeur supprimé a retiré ses voies de ces bus : { $text }. Un bus resté avec moins de deux lignes a été dissocié.
notice-source-removed = { $text } a été supprimé : les décodeurs qui lisaient ses canaux ont maintenant ces rôles vides. Choisissez-leur d'autres canaux.
notice-outputs-removed = Une formule que lisaient d'autres décodeurs n'existe plus, ils ont donc perdu ce canal : { $text }. Choisissez-leur d'autres canaux.
notice-channel-names-cleared = Certains noms de canaux de ce fichier ne sont plus autorisés (un nom utilisé deux fois ou contenant un point), ces canaux affichent donc leur libellé par défaut : { $text }. Renommez-les si vous le souhaitez.
notice-results-outdated = Les résultats enregistrés de ces décodeurs proviennent d'une version antérieure, ils sont donc décodés à nouveau : { $text }.
settings-save-decoder-results = Enregistrer les résultats décodés avec la session
settings-save-decoder-results-note = Le fichier est plus volumineux. Sans cela, les décodeurs se relancent à l'ouverture du fichier.

### Tabs
tabs-capture = Capture
tabs-unsaved-capture = { $rate }, { $length }
tabs-untitled = Sans titre { $number }
tabs-keep = Garder cette capture dans son propre onglet
tabs-close = Fermer
tabs-clear = Vider
tabs-copy = Copier vers
tabs-copy-decoders = Décodeurs
tabs-copy-channels = Réglages des canaux
tabs-copy-all = Tous les réglages
tabs-locked = Impossible de changer d'onglet pendant une capture ou une opération sur un fichier
notice-tab-restore-failed = Un onglet de la session précédente n'a pas pu être restauré et s'affiche vide : { $text }
dialog-close-tab-title = Fermer l'onglet ?
dialog-close-tab-body = L'onglet « { $text } » n'a pas été enregistré. Que voulez-vous en faire ?
dialog-close-failed-title = Onglets non conservés
dialog-close-failed-body = Ces onglets n'ont pas pu être conservés pour le prochain démarrage : { $text }. Enregistrez-les dans des fichiers, fermez quand même en les perdant, ou revenez en arrière.
dialog-close-anyway = Fermer quand même
dialog-overwrite-open-title = Remplacer le fichier ouvert ?
dialog-overwrite-open-body = Le fichier « { $text } » est ouvert dans un autre onglet. L'enregistrer ici le remplace ; cet onglet continue d'afficher ses propres données.
dialog-overwrite-open-confirm = Remplacer

notice-unknown-option = Ces options de la ligne de commande sont inconnues et ont été ignorées : { $text }. Les fichiers indiqués sur la ligne de commande sont tout de même ouverts.
status-files-waiting = { $count ->
    [one] 1 fichier en attente
   *[other] { FORMAT_NUMBER($count) } fichiers en attente
}
instance-unreachable-title = Logic Analyzer est déjà lancé
instance-unreachable-body = Logic Analyzer est déjà en cours d'exécution mais ne répond pas : le fichier n'a pas pu y être ouvert. Passez à sa fenêtre, ou fermez-le (ou arrêtez-le dans le gestionnaire des tâches) et réessayez.
decoder-pcf8574-name = Extenseur de ports I2C
decoder-pcf8574-description = Lit les résultats d'un décodeur I2C et suit les huit broches P0 à P7 d'un PCF8574 ou PCF8574A : chaque octet écrit dans la puce les fixe, chaque octet lu les montre. Les broches sont des canaux virtuels que d'autres décodeurs peuvent lire.
decoder-pcf8574-chip = Puce
decoder-pcf8574-chip-pcf8574 = PCF8574 (0x20–0x27)
decoder-pcf8574-chip-pcf8574a = PCF8574A (0x38–0x3F)
decoder-pcf8574-address = Broches d'adresse A2 A1 A0
decoder-parallel-name = Bus parallèle
decoder-parallel-description = Lit un bus parallèle (lignes de données et d’adresse, strobes de lecture et d’écriture, sélection de boîtier et lignes de contrôle) : un cycle à chaque front d’échantillonnage d’un strobe, avec son sens, son adresse et ses données. Un préréglage fixe les niveaux et les fronts d’un bus connu et trouve ses lignes par leur nom.
decoder-logic-name = Expressions logiques
decoder-logic-description = Calcule des canaux à partir de canaux avec des formules dans un sous-ensemble de VHDL (and, or, xor, not, tranches, comparaisons, when … else). Chaque sortie est un canal qui peut être affiché comme piste et lu par d’autres décodeurs ; les entrées sont trouvées par leur nom.
decoder-logic-option-formulas = Formules
logic-apply = Appliquer
logic-inputs = Entrées
logic-not-applied = Modifications non appliquées
logic-input-name = Nom de la nouvelle entrée
logic-input-add = Ajouter une entrée
logic-input-name-invalid = Ce n'est pas un nom que les formules peuvent utiliser : une lettre latine, puis des lettres, des chiffres et des tirets bas isolés, au plus 16 caractères, et pas un mot réservé.
logic-input-name-taken = Une autre entrée ou une sortie porte ce nom.
logic-input-rename = Renommer en…
logic-input-remove = Supprimer l'entrée
logic-input-to-choose = À choisir : rien n'est calculé tant que chaque ligne n'a pas de canal.
logic-error-syntax = Attendu : { $expected ->
    [value] une valeur
    [name] un nom
    [number] un nombre
    [bit] '0' ou '1'
    [assign] « <= »
    [semicolon] « ; »
    [close] « ) »
    [else] « else »
    [downto] « downto »
    [quote] « " »
   *[formula] une formule
}, trouvé : { $at ->
    [end] la fin du texte
    [line-end] la fin de la ligne
   *[token] « { $found } »
}.
logic-error-mixed = « { $first } » et « { $second } » demandent des parenthèses qui montrent lequel vient d'abord.
logic-error-chain = « { $operator } » ne peut pas être enchaîné : ajoutez des parenthèses.
logic-error-reserved = « { $name } » est un mot réservé et ne peut pas être un nom.
logic-error-name = « { $name } » n'est pas un nom valide : une lettre latine, puis des lettres, des chiffres et des soulignés isolés, 16 caractères au plus.
logic-error-bits = { $text } n'est pas une chaîne de bits valide : de 1 à 32 bits de 0 et de 1, ou des chiffres hexadécimaux après x.
logic-error-downto = Écrivez les indices du plus haut au plus bas avec « downto ».
logic-error-index = { $name }({ $index }) dépasse l'entrée, qui a { $width } lignes.
logic-error-width = Les côtés ont { $left } et { $right } bits : comparez des valeurs de même largeur.
logic-error-not-bit = « { $name } » a plusieurs lignes : prenez-en une avec un indice ou comparez-la à une chaîne de bits.
logic-error-twice = « { $name } » est affecté deux fois.
logic-error-order = « { $name } » est utilisé avant sa formule : placez cette formule plus haut.
logic-error-input-output = « { $name } » est le nom d'une entrée et ne peut pas être une sortie.
logic-error-too-many = Limite de { $limit } dépassée : 32 sorties au plus, 32 lignes dans une entrée et 96 lignes d'entrée en tout.
logic-error-too-deep = Imbrication de plus de { $limit } niveaux : découpez la formule.
logic-error-too-long = Le texte dépasse { $limit } octets.
logic-error-more = Autres problèmes non affichés : { $count }.
decoder-parallel-bus-d = Données (D)
decoder-parallel-bus-a = Adresse (A, facultatif)
decoder-parallel-signal-rd = Strobe de lecture (RD, facultatif)
decoder-parallel-signal-wr = Strobe d’écriture (WR, facultatif)
decoder-parallel-signal-iord = Strobe de lecture E/S (IORD, facultatif)
decoder-parallel-signal-iowr = Strobe d’écriture E/S (IOWR, facultatif)
decoder-parallel-signal-e = Strobe de validation (E, facultatif)
decoder-parallel-signal-psen = Validation mémoire programme (PSEN, facultatif)
decoder-parallel-signal-ale = Verrouillage d’adresse (ALE, facultatif)
decoder-parallel-signal-rw = Lecture/écriture (R/W, facultatif)
decoder-parallel-signal-cs = Sélection de boîtier (CS, facultatif)
decoder-parallel-signal-io-m = E/S ou mémoire (IO/M, facultatif)
decoder-parallel-signal-rs = Sélection de registre (RS, facultatif)
decoder-parallel-signal-ready = Prêt (READY, facultatif)
decoder-parallel-option-preset = Préréglage
decoder-parallel-preset-none = Aucun
decoder-parallel-preset-memory = Mémoire (RD, WR, CS actifs à l’état bas)
decoder-parallel-preset-i8080 = Intel 8080 (IO/M)
decoder-parallel-preset-m6800 = Motorola 6800 (E, R/W)
decoder-parallel-preset-i8051 = Intel 8051 (ALE, PSEN, AD)
decoder-parallel-preset-multibus = Multibus (XACK)
decoder-parallel-preset-hd44780 = Afficheur HD44780, câblé directement
decoder-parallel-preset-hd44780-backpack = Afficheur HD44780 par un module PCF8574
decoder-parallel-option-rd-level = Niveau actif de RD
decoder-parallel-option-wr-level = Niveau actif de WR
decoder-parallel-option-iord-level = Niveau actif de IORD
decoder-parallel-option-iowr-level = Niveau actif de IOWR
decoder-parallel-option-psen-level = Niveau actif de PSEN
decoder-parallel-option-e-level = Niveau actif de E
decoder-parallel-option-ale-level = Niveau actif de ALE
decoder-parallel-option-cs-level = Niveau actif de CS
decoder-parallel-option-rd-edge = Front d’échantillonnage de RD
decoder-parallel-option-wr-edge = Front d’échantillonnage de WR
decoder-parallel-option-iord-edge = Front d’échantillonnage de IORD
decoder-parallel-option-iowr-edge = Front d’échantillonnage de IOWR
decoder-parallel-option-psen-edge = Front d’échantillonnage de PSEN
decoder-parallel-option-e-edge = Front d’échantillonnage de E
decoder-parallel-option-rw-read = Niveau de R/W pour une lecture
decoder-parallel-option-io-m-io = Niveau de IO/M pour les E/S
decoder-parallel-option-settle = Temps de stabilisation sans strobe (échantillons)
decoder-parallel-choice-low = Bas
decoder-parallel-choice-high = Haut
decoder-parallel-choice-end = Fin de l’impulsion
decoder-parallel-choice-start = Début de l’impulsion
ann-parallel-write-max = É { $value }
ann-parallel-write-full = É { $second }
ann-parallel-write = É { $third }
ann-parallel-write-bare = É
ann-parallel-read-max = L { $value }
ann-parallel-read-full = L { $second }
ann-parallel-read = L { $third }
ann-parallel-read-bare = L
ann-parallel-cycle-max = { $value }
ann-parallel-cycle-full = { $second }
ann-parallel-cycle = { $third }
ann-parallel-cycle-bare = ?
ann-parallel-unstable = instable : { $value }
ann-parallel-overlap = strobes de lecture et d’écriture ensemble
ann-pcf8574-write-full = 0x{ $value } · { $second }
ann-pcf8574-write = 0x{ $value }
ann-pcf8574-write-bare = { $value }
ann-pcf8574-read-long = lu 0x{ $value } · { $second }
ann-pcf8574-read = L { $value }
ann-pcf8574-nak-long = non acquitté
ann-pcf8574-nak = NAK
# Le menu contextuel d’une piste et l’en-tête d’un bus (spécification 028).
lane-menu-make-bus = Créer un bus
lane-menu-show-value = Afficher comme valeur
lane-menu-show-lines = Afficher en lignes
lane-menu-fold = Replier
lane-menu-unfold = Déplier
lane-menu-rename-bus = Renommer
lane-menu-ungroup = Dissocier
bus-missing = { $count ->
    [one] ligne manquante : { $text }
   *[other] lignes manquantes : { $text }
}
# Les refus de la règle des noms des bus, avec le canal (spécification 028).
refused-bus-repeat = Le canal { $text } a le même numéro qu’une autre ligne du bus. Choisissez des lignes de numéros différents. Rien n’a été modifié.
refused-bus-other-prefix = Le nom du canal { $text } ne commence pas comme ceux des autres lignes. Choisissez des lignes dont les noms partagent un préfixe, comme D0 à D7. Rien n’a été modifié.
refused-bus-no-number = Le nom du canal { $text } ne se termine pas par un nombre. Choisissez des lignes nommées avec un numéro, comme D0 à D7, ou renommez le canal. Rien n’a été modifié.
refused-bus-in-bus = Le canal { $text } est déjà une ligne d’un bus. Choisissez d’autres lignes, ou dissociez d’abord ce bus. Rien n’a été modifié.
refused-bus-too-wide = Les lignes jusqu’au canal { $text } couvrent plus de 32 numéros. Choisissez des lignes qui couvrent au plus 32 numéros. Rien n’a été modifié.
refused-bus-too-few = Un bus demande au moins deux lignes, et aucune ligne voisine du canal { $text } n’a le même préfixe. Sélectionnez les lignes à grouper, ou renommez les canaux. Rien n’a été modifié.
channel-picker-group-buses = Bus
channel-picker-bus-lines = { $count ->
    [one] { FORMAT_NUMBER($count) } ligne
   *[other] { FORMAT_NUMBER($count) } lignes
}
notice-bus-lines-left-out = Le bus a plus de lignes que le décodeur n'en lit ; celles-ci ont été laissées de côté : { $text }.
