### status: draft
### Maschinell übersetzter Entwurf; muss von einer Person mit Deutsch als Muttersprache geprüft werden.

### Anwendung

app-title = Logic Analyzer

### Status und Aufnahmeergebnisse

status-idle = Bereit
status-capturing = Aufnahme läuft
status-saving = Wird gespeichert
status-loading = Wird geladen
status-cropping = Daten werden gelöscht
status-closing = Wird geschlossen
status-memory = { $used } / { $limit }
end-reason-completed = Aufnahme abgeschlossen
end-reason-stopped = Von Ihnen angehalten
end-reason-memory-limit = Speichergrenze erreicht
end-reason-disconnected = Gerät getrennt
end-reason-device-error = Gerätefehler
end-reason-samples-lost = Mit verlorenen Samples abgeschlossen
end-reason-loaded = Aus Datei geladen
notice-device-removed = Das ausgewählte Gerät „{ $text }“ ist nicht mehr verfügbar; das Standardgerät wurde ausgewählt.

### Menüs

menu-file = Datei
menu-file-new = Neue Aufnahme
menu-file-close-tab = Tab schließen
menu-file-quit = Beenden
menu-capture = Aufnahme
menu-capture-start = Starten
menu-capture-stop = Anhalten
menu-capture-restart-device = Gerät neu starten
menu-capture-bootloader = Neustart im Bootloader
menu-capture-keep = Aufnahme in neuem Tab behalten

### Werkzeugleiste, Ansicht und Dialoge

toolbar-device = Gerät
toolbar-rate = Abtastrate (Hz)
toolbar-rate-choice = Abtastrate
toolbar-seed = Startwert
toolbar-seed-random = zufällig
toolbar-profile = Signal
profile-sparse = Spärlich
profile-normal = Normal
profile-dense = Dicht
toolbar-start = Starten
toolbar-stop = Anhalten
status-simulated = Simuliert
status-incomplete = Unvollständig
status-unsaved = Nicht gespeicherte Änderungen
view-no-capture = Noch keine Aufnahme. Wählen Sie ein Gerät und drücken Sie Starten.
view-empty = Die Aufnahme enthält keine Samples.
view-cannot-draw = Die Signale können nicht gezeichnet werden.
channel-default = Kanal { $number }
# The short mark of the lane of a virtual channel that is too low for its identifier under the name.
lane-virtual = virt
dialog-unsaved-title = Nicht gespeicherte Aufnahme
dialog-unsaved-body = Die Aufnahme wurde nicht gespeichert. Was möchten Sie damit tun?
dialog-save = Speichern
dialog-discard = Verwerfen
dialog-cancel = Abbrechen

### Ansicht und Kanäle

menu-view = Ansicht
menu-view-zoom-in = Vergrößern
menu-view-zoom-out = Verkleinern
menu-view-fit = Alles anzeigen
menu-view-start = Zum Anfang
menu-view-end = Zum Ende
menu-view-pan-left = Nach links
menu-view-pan-right = Nach rechts
menu-view-page-left = Seite zurück
menu-view-page-right = Seite vor
menu-capture-follow = Neueste Daten folgen
channel-reset = Zurücksetzen

### Meldungen

notice-dismiss = Schließen
notice-dismiss-all = Alle schließen
notice-log = Protokollordner anzeigen
notice-list = Meldungen
menu-help = Hilfe
menu-help-log = Protokollordner anzeigen

### Markierungen und Messungen

menu-markers = Markierungen
menu-markers-place-single = Einzelmarkierung setzen
menu-markers-place-pair = Markierungspaar setzen
menu-markers-cancel = Platzieren abbrechen
menu-markers-previous = Vorherige Markierung
menu-markers-next = Nächste Markierung
menu-markers-remove = Markierung entfernen
menu-markers-remove-all = Alle Markierungen entfernen
menu-markers-snap = An Flanken einrasten
panel-markers = Markierungen
marker-single-add = Einzelmarkierung
marker-pair-add = Markierungspaar
marker-empty = Keine Markierungen. Mit den Schaltflächen oben fügen Sie eine hinzu.
marker-placing-single = Klicken, um die Markierung zu setzen. Esc bricht ab.
marker-placing-pair-first = Klicken, um das erste Ende des Paars zu setzen. Esc bricht ab.
marker-placing-pair-second = Klicken, um das zweite Ende zu setzen. Esc bricht ab.
marker-zoomed-in = Hineingezoomt, um die Flanke zu finden. Die Ansicht kehrt nach einem Klick oder mit Esc zurück.
marker-limit = Das Limit von 64 Markierungen ist erreicht. Löschen Sie eine, um eine neue hinzuzufügen.
marker-delete = Löschen
marker-comment = Kommentar
marker-make-pair = Paar bilden
marker-join-hint = Den zweiten einzelnen Marker anklicken. Esc bricht ab.
marker-action-origin = Zeit ab hier zählen
marker-action-origin-reset = Zeit zählt ab dem Anfang
marker-action-cut-left = Daten links löschen
marker-action-cut-right = Daten rechts löschen
marker-action-scroll = Dorthin scrollen
marker-action-trim = Auf das Paar zuschneiden
marker-action-fit = Ansicht an das Paar anpassen
marker-action-split = In zwei Einzelmarkierungen umwandeln
marker-cut-disabled-running = Nicht möglich, solange eine Aufnahme läuft
marker-cut-disabled-nothing = Auf dieser Seite gibt es nichts zu löschen
marker-cut-pair-removed = Paare mit nur einem verbleibenden Ende wurden entfernt: { $text }.
dialog-crop-title = Daten löschen?
dialog-crop-left-body = Die Daten links von der Markierung werden gelöscht: { $lost } ({ $percent } %). Es bleiben { $kept }. Das kann nicht rückgängig gemacht werden.
dialog-crop-right-body = Die Daten rechts von der Markierung werden gelöscht: { $lost } ({ $percent } %). Es bleiben { $kept }. Das kann nicht rückgängig gemacht werden.
dialog-crop-pair-body = Nur die Daten zwischen den Enden des Paars bleiben erhalten: { $kept }. { $lost } ({ $percent } %) werden gelöscht. Das kann nicht rückgängig gemacht werden.
dialog-crop-confirm = Löschen
dialog-cropping = Daten werden gelöscht
marker-colour-0 = Rot
marker-colour-1 = Bernstein
marker-colour-2 = Grün
marker-colour-3 = Türkis
marker-colour-4 = Blau
marker-colour-5 = Violett
marker-colour-6 = Rosa
marker-colour-7 = Grau
panel-capture = Aufnahme
panel-view-capture = Aufnahmeeinstellungen
panel-view-decoders = Decoder
panel-view-markers = Marker und Messen
capture-length-seconds = Länge (Sekunden)
capture-length-samples = Abtastwerte: { $count }
capture-length-invalid = Geben Sie die Länge als Zahl in Sekunden ein, zum Beispiel 2,5.
capture-length-decimals = Höchstens neun Stellen nach dem Komma.
capture-length-small = Das ist bei dieser Abtastrate weniger als ein Abtastwert.
capture-length-large = Das ist länger, als eine Aufnahme sein kann.
capture-length-no-rate = Stellen Sie zuerst die Abtastrate ein.
# Der Trigger einer Aufnahme (bei einem Gerät mit Trigger).
trigger-type = Trigger
trigger-none = Kein Trigger
trigger-level-low = Pegel: niedrig
trigger-level-high = Pegel: hoch
trigger-rising = Steigende Flanke
trigger-falling = Fallende Flanke
trigger-any = Beliebige Flanke
trigger-pattern = Muster
trigger-fast-pattern = Schnelles Muster
trigger-channel = Triggerkanal (erster Kanal eines Musters)
trigger-pattern-levels = Musterpegel, erster Kanal zuerst (0 oder 1)
capture-pre-trigger = Abtastwerte vor dem Trigger
capture-after-trigger = Abtastwerte nach dem Trigger: { $count }
capture-bursts = Bursts (0 für eine Aufnahme)
# Ketten von Platinen, die gemeinsam aufnehmen (sichtbar, wenn eine verkettbare Platine angeschlossen ist).
chain-title = Ketten von Platinen
chain-help = Verdrahtete Platinen nehmen wie ein Gerät auf. Wählen Sie die Platinen der Reihe nach; die erste ist der Master.
chain-name = Name der Kette
chain-create = Kette anlegen
chain-remove = Entfernen
chain-shift = Versatz
chain-master = Master
chain-slave = Slave
chain-no-boards = Keine verkettbare Platine ist frei.
chain-board-missing = (nicht angeschlossen)
capture-channels = Aufzunehmende Kanäle
capture-channels-all = Alle
capture-channels-none = Keine
capture-no-channel = Kein Kanal gewählt: Wählen Sie mindestens einen zum Starten.

### Sitzungsdateien

menu-file-open = Öffnen…
menu-file-save = Speichern
menu-file-save-as = Speichern unter…
menu-file-recent = Zuletzt verwendet
menu-file-recent-empty = Keine letzten Dateien
menu-file-recent-missing = (fehlt)
menu-file-recent-remove-missing = Fehlende Einträge entfernen
menu-file-recent-clear = Liste leeren
dialog-saving = Sitzung wird gespeichert…
dialog-opening = Sitzung wird geöffnet…
dialog-open-title = Sitzung öffnen
dialog-save-title = Sitzung speichern
dialog-filter-session = Logikanalysator-Sitzungen
title-untitled = Unbenannte Aufnahme
notice-view-newer = Die Ansichtseinstellungen dieser Datei stammen aus einer neueren Version und wurden nicht angewendet. Sie bleiben unverändert in der Datei.

### Einstellungen und Info

menu-file-settings = Einstellungen…
menu-view-scale-up = Größere Oberfläche
menu-view-next-tab = Nächster Tab
menu-view-previous-tab = Vorheriger Tab
menu-view-scale-down = Kleinere Oberfläche
menu-view-sample-marks = Messpunkte anzeigen
menu-help-about = Über
settings-title = Einstellungen
settings-unsaved-title = Nicht gespeicherte Aufnahme
settings-remember-choice = Auswahl merken
settings-language = Sprache
settings-theme = Farbschema
theme-system = Wie das System
theme-light = Hell
theme-dark = Dunkel
theme-high-contrast = Hoher Kontrast
settings-scale = Skalierung
settings-memory = Speichergrenze einer Aufnahme
settings-memory-unit = MiB
settings-memory-note = Gilt für die nächste Aufnahme.
settings-memory-invalid = Geben Sie eine ganze Zahl in MiB von { $min } bis { $max } ein.
dialog-close = Schließen
about-title = Über
about-body = Logic Analyzer { $version }. Zeichnet digitale Signale auf und zeigt sie auf einer Zeitleiste; ein simuliertes Gerät erlaubt das Ausprobieren ohne Hardware.
about-license = Freie Software unter der GNU General Public License, Version 3.

### Decoders: the sample decoder
decoder-sample-clocked-bits-name = Getaktete Bits
decoder-sample-clocked-bits-description = Liest Bits von einer Datenleitung bei den Flanken einer Taktleitung und fasst sie zu Bytes zusammen. Ein Beispiel-Decoder, der zeigt, was Decoder können.
decoder-sample-clocked-bits-signal-clock = Takt
decoder-sample-clocked-bits-signal-data = Daten
decoder-sample-clocked-bits-option-clock_edge = Taktflanke
decoder-sample-clocked-bits-choice-clock_edge-rising = Steigend
decoder-sample-clocked-bits-choice-clock_edge-falling = Fallend
decoder-sample-clocked-bits-option-bit_order = Bitreihenfolge
decoder-sample-clocked-bits-choice-bit_order-msb = Höchstwertiges Bit zuerst
decoder-sample-clocked-bits-choice-bit_order-lsb = Niedrigstwertiges Bit zuerst
decoder-sample-clocked-bits-option-bits = Bits pro Byte
decoder-sample-clocked-bits-option-idle = Leerlaufgrenze (Abtastwerte)
ann-sample-clocked-bits-byte = Byte { $value }
ann-sample-clocked-bits-bit = Bit { $value }
ann-sample-clocked-bits-incomplete = Unvollständiges Byte: { $value } Bits
ann-sample-clocked-bits-gap = Hier gingen Abtastwerte verloren

### Decoders: I2C
decoder-i2c-name = I2C
decoder-i2c-description = Liest den I2C-Bus (zwei Leitungen, Takt und Daten): Adresse, Bytes und Bestätigungen jeder Übertragung.
decoder-i2c-signal-scl = Takt (SCL)
decoder-i2c-signal-sda = Daten (SDA)
decoder-i2c-option-address = Adressschreibweise
decoder-i2c-choice-address-addr7 = 7-Bit-Adresse (ohne Richtungsbit)
decoder-i2c-choice-address-addr8 = 8-Bit-Wert (mit Richtungsbit)
decoder-i2c-option-radix = Zahlenbasis
decoder-i2c-choice-radix-hex = Hexadezimal
decoder-i2c-choice-radix-dec = Dezimal
decoder-i2c-choice-radix-bin = Binär
ann-i2c-start = Start
ann-i2c-repeated-start = Wiederholter Start
ann-i2c-stop = Stopp
ann-i2c-transaction-write = Schreiben an { $value }
ann-i2c-transaction-read = Lesen von { $value }
ann-i2c-transaction-write-long = Schreiben an { $value }: { $second }
ann-i2c-transaction-read-long = Lesen von { $value }: { $second }
ann-i2c-address-write = Adresse { $value } (Schreiben)
ann-i2c-address-read = Adresse { $value } (Lesen)
ann-i2c-data = Daten { $value }
ann-i2c-ack = ACK
ann-i2c-nak = NAK
ann-i2c-incomplete = Unvollständige Übertragung
ann-i2c-error-byte-cut = Byte nach { $value } Bits abgebrochen
ann-i2c-error-address-nak = Adresse { $value } nicht bestätigt
ann-i2c-error-data-nak = Daten { $value } nicht bestätigt
ann-i2c-error-empty = Leere Übertragung: keine Adresse
ann-i2c-error-gap = Hier gingen Abtastwerte verloren

decoder-spi-name = SPI
decoder-spi-description = Liest den SPI-Bus (Takt, Enable und eine oder zwei Datenleitungen): die Rahmen und Wörter jeder Übertragung mit dem Wert auf jeder Datenleitung.
decoder-spi-signal-mosi = Datenausgang (MOSI, optional)
decoder-spi-signal-miso = Dateneingang (MISO, optional)
decoder-spi-signal-clk = Takt (SCLK)
decoder-spi-signal-enable = Enable (Chip-Select, optional)
decoder-spi-option-order = Bitreihenfolge
decoder-spi-option-bits = Bits pro Wort (1 bis 64)
decoder-spi-option-cpol = Taktpolarität (CPOL)
decoder-spi-option-cpha = Taktphase (CPHA)
decoder-spi-option-enable-active = Enable-Leitung
decoder-spi-choice-order-msb = Höchstwertiges Bit zuerst
decoder-spi-choice-order-lsb = Niedrigstwertiges Bit zuerst
decoder-spi-choice-cpol-0 = CPOL = 0: Takt im Ruhezustand niedrig
decoder-spi-choice-cpol-1 = CPOL = 1: Takt im Ruhezustand hoch
decoder-spi-choice-cpha-0 = CPHA = 0: Daten bei der ersten Taktflanke gelesen
decoder-spi-choice-cpha-1 = CPHA = 1: Daten bei der zweiten Taktflanke gelesen
decoder-spi-choice-enable-active-low = Aktiv niedrig
decoder-spi-choice-enable-active-high = Aktiv hoch
ann-spi-word-mosi-full = MOSI: { $value }
ann-spi-word-mosi = { $value }
ann-spi-word-mosi-bare = { $second }
ann-spi-word-miso-full = MISO: { $value }
ann-spi-word-miso = { $value }
ann-spi-word-miso-bare = { $second }
ann-spi-word-incomplete = Unvollständiges Wort: { $second } Bits ({ $value })
ann-spi-error-clock-not-idle-low = Der Takt war nicht niedrig (sein Ruhepegel), als der Rahmen begann
ann-spi-error-clock-not-idle-high = Der Takt war nicht hoch (sein Ruhepegel), als der Rahmen begann
ann-spi-error-gap = Hier gingen Abtastwerte verloren
ann-spi-enable-start = Rahmenanfang
ann-spi-enable-end = Rahmenende
ann-spi-clock-sample = Bit gelesen

decoder-uart-name = UART
decoder-uart-description = Liest eine serielle Leitung (ein Draht, kein Takt): die Rahmen aus Startbit, Daten, Parität und Stoppbits mit der angegebenen Baudrate, mit dem Byte jedes Rahmens.
decoder-uart-signal-line = Leitung
decoder-uart-option-baud = Baudrate
decoder-uart-option-data-bits = Datenbits (5 bis 9)
decoder-uart-option-parity = Parität
decoder-uart-option-stop-bits = Stoppbits
decoder-uart-option-order = Bitreihenfolge
decoder-uart-option-invert = Signal invertiert
decoder-uart-option-mode = Modus
decoder-uart-choice-parity-none = Keine
decoder-uart-choice-parity-even = Gerade
decoder-uart-choice-parity-odd = Ungerade
decoder-uart-choice-parity-mark = Mark (immer 1)
decoder-uart-choice-parity-space = Space (immer 0)
decoder-uart-choice-stop-1 = 1 Stoppbit
decoder-uart-choice-stop-1-5 = 1,5 Stoppbits
decoder-uart-choice-stop-2 = 2 Stoppbits
decoder-uart-choice-order-lsb = Niedrigstwertiges Bit zuerst
decoder-uart-choice-order-msb = Höchstwertiges Bit zuerst
decoder-uart-choice-mode-normal = Normal
decoder-uart-choice-mode-address-msb0 = Adresse, wenn das höchstwertige Bit 0 ist
decoder-uart-choice-mode-address-msb1 = Adresse, wenn das höchstwertige Bit 1 ist
ann-uart-char-full = { $value } { $third }
ann-uart-char = { $value }
ann-uart-char-bare = { $second }
ann-uart-byte-full = { $value }
ann-uart-byte = { $value }
ann-uart-byte-bare = { $second }
ann-uart-address-full = Adresse { $value }
ann-uart-address = { $value }
ann-uart-address-bare = { $second }
ann-uart-data-full = Daten { $value }
ann-uart-data = { $value }
ann-uart-data-bare = { $second }
ann-uart-break = Break
ann-uart-incomplete = Unvollständiger Rahmen
ann-uart-error-parity = Paritätsfehler
ann-uart-error-framing = Rahmenfehler
ann-uart-error-baud-too-high = Die Baudrate ist für die Abtastrate der Aufnahme zu hoch
ann-uart-error-gap = Hier gingen Abtastwerte verloren
ann-uart-start = Start
ann-uart-bit-read = Bit gelesen
decoder-modbus-name = Modbus RTU
decoder-modbus-description = Liest die Ergebnisse von einem oder zwei UART-Dekodern: die Leitung des Masters (Anfragen) und die Leitung des Slaves (Antworten). Teilt die Bytes an den Pausen des Protokolls in Nachrichten, prüft die CRC, ordnet Anfragen und Antworten zu und liest die Daten der gängigen Funktionen.
decoder-modbus-input-tx = Master-Leitung (TX-Dekoder)
decoder-modbus-input-rx = Slave-Leitung (RX-Dekoder)
decoder-modbus-option-silence-us = Pause zwischen Nachrichten (µs, 0 = automatisch)
decoder-modbus-option-check = Prüfwert verifizieren
decoder-modbus-option-registers = Registeranzeige
decoder-modbus-choice-registers-hex = Hexadezimal
decoder-modbus-choice-registers-dec = Dezimal
ann-modbus-req-3-full = { $value }: Halteregister lesen, { $third } ab { $second }
ann-modbus-req-3 = Halteregister lesen
ann-modbus-req-3-bare = { $value } · F03
ann-modbus-rsp-3-full = { $value }: { $second } Register: { $third }
ann-modbus-rsp-3 = Halteregister lesen
ann-modbus-rsp-3-bare = { $value } · F03
ann-modbus-req-1-full = { $value }: Spulen lesen, { $third } ab { $second }
ann-modbus-req-1 = Spulen lesen
ann-modbus-req-1-bare = { $value } · F01
ann-modbus-req-2-full = { $value }: Diskrete Eingänge lesen, { $third } ab { $second }
ann-modbus-req-2 = Diskrete Eingänge lesen
ann-modbus-req-2-bare = { $value } · F02
ann-modbus-req-4-full = { $value }: Eingangsregister lesen, { $third } ab { $second }
ann-modbus-req-4 = Eingangsregister lesen
ann-modbus-req-4-bare = { $value } · F04
ann-modbus-req-5-full = { $value }: Einzelne Spule schreiben { $second } = { $third }
ann-modbus-req-5 = Einzelne Spule schreiben
ann-modbus-req-5-bare = { $value } · F05
ann-modbus-req-6-full = { $value }: Einzelnes Register schreiben { $second } = { $third }
ann-modbus-req-6 = Einzelnes Register schreiben
ann-modbus-req-6-bare = { $value } · F06
ann-modbus-req-15-full = { $value }: Mehrere Spulen schreiben, { $third } ab { $second }
ann-modbus-req-15 = Mehrere Spulen schreiben
ann-modbus-req-15-bare = { $value } · F15
ann-modbus-req-16-full = { $value }: Mehrere Register schreiben, { $third } ab { $second }
ann-modbus-req-16 = Mehrere Register schreiben
ann-modbus-req-16-bare = { $value } · F16
ann-modbus-req-22-full = { $value }: Register mit Maske schreiben { $second }, Masken { $third }
ann-modbus-req-22 = Register mit Maske schreiben
ann-modbus-req-22-bare = { $value } · F22
ann-modbus-req-23-full = { $value }: Mehrere Register lesen/schreiben: lesen { $second }, schreiben { $third }
ann-modbus-req-23 = Mehrere Register lesen/schreiben
ann-modbus-req-23-bare = { $value } · F23
ann-modbus-req-43-full = { $value }: Geräteidentifikation lesen, Kategorie { $second }, ab Objekt { $third }
ann-modbus-req-43 = Geräteidentifikation lesen
ann-modbus-req-43-bare = { $value } · F43
ann-modbus-rsp-1-full = { $value }: { $second } Bytes (Spulen): { $third }
ann-modbus-rsp-1 = Spulen lesen
ann-modbus-rsp-1-bare = { $value } · F01
ann-modbus-rsp-2-full = { $value }: { $second } Bytes (Eingänge): { $third }
ann-modbus-rsp-2 = Diskrete Eingänge lesen
ann-modbus-rsp-2-bare = { $value } · F02
ann-modbus-rsp-4-full = { $value }: { $second } Register: { $third }
ann-modbus-rsp-4 = Eingangsregister lesen
ann-modbus-rsp-4-bare = { $value } · F04
ann-modbus-rsp-5-full = { $value }: Einzelne Spule schreiben { $second }: { $third }
ann-modbus-rsp-5 = Einzelne Spule schreiben
ann-modbus-rsp-5-bare = { $value } · F05
ann-modbus-rsp-6-full = { $value }: Einzelnes Register schreiben { $second }: { $third }
ann-modbus-rsp-6 = Einzelnes Register schreiben
ann-modbus-rsp-6-bare = { $value } · F06
ann-modbus-rsp-15-full = { $value }: Mehrere Spulen schreiben ab { $second }: { $third }
ann-modbus-rsp-15 = Mehrere Spulen schreiben
ann-modbus-rsp-15-bare = { $value } · F15
ann-modbus-rsp-16-full = { $value }: Mehrere Register schreiben ab { $second }: { $third }
ann-modbus-rsp-16 = Mehrere Register schreiben
ann-modbus-rsp-16-bare = { $value } · F16
ann-modbus-rsp-22-full = { $value }: Register mit Maske schreiben { $second }: { $third }
ann-modbus-rsp-22 = Register mit Maske schreiben
ann-modbus-rsp-22-bare = { $value } · F22
ann-modbus-rsp-23-full = { $value }: { $second } Register: { $third }
ann-modbus-rsp-23 = Mehrere Register lesen/schreiben
ann-modbus-rsp-23-bare = { $value } · F23
ann-modbus-rsp-43-full = { $value }: Geräteidentifikation lesen: { $second } Objekte, Konformitätsstufe { $third }
ann-modbus-rsp-43 = Geräteidentifikation lesen
ann-modbus-rsp-43-bare = { $value } · F43
ann-modbus-fn-other-full = { $value }: Funktion { $second }, { $third } Bytes
ann-modbus-fn-other = Funktion { $second }
ann-modbus-fn-other-bare = { $value } · { $second }
ann-modbus-exception-1-full = { $value }: Funktion { $second } fehlgeschlagen: Ungültige Funktion
ann-modbus-exception-1 = Ungültige Funktion
ann-modbus-exception-1-bare = { $value } · { $third }
ann-modbus-exception-2-full = { $value }: Funktion { $second } fehlgeschlagen: Ungültige Datenadresse
ann-modbus-exception-2 = Ungültige Datenadresse
ann-modbus-exception-2-bare = { $value } · { $third }
ann-modbus-exception-3-full = { $value }: Funktion { $second } fehlgeschlagen: Ungültiger Datenwert
ann-modbus-exception-3 = Ungültiger Datenwert
ann-modbus-exception-3-bare = { $value } · { $third }
ann-modbus-exception-4-full = { $value }: Funktion { $second } fehlgeschlagen: Gerätefehler
ann-modbus-exception-4 = Gerätefehler
ann-modbus-exception-4-bare = { $value } · { $third }
ann-modbus-exception-5-full = { $value }: Funktion { $second } fehlgeschlagen: Bestätigung
ann-modbus-exception-5 = Bestätigung
ann-modbus-exception-5-bare = { $value } · { $third }
ann-modbus-exception-6-full = { $value }: Funktion { $second } fehlgeschlagen: Gerät beschäftigt
ann-modbus-exception-6 = Gerät beschäftigt
ann-modbus-exception-6-bare = { $value } · { $third }
ann-modbus-exception-8-full = { $value }: Funktion { $second } fehlgeschlagen: Speicherparitätsfehler
ann-modbus-exception-8 = Speicherparitätsfehler
ann-modbus-exception-8-bare = { $value } · { $third }
ann-modbus-exception-10-full = { $value }: Funktion { $second } fehlgeschlagen: Gateway-Pfad nicht verfügbar
ann-modbus-exception-10 = Gateway-Pfad nicht verfügbar
ann-modbus-exception-10-bare = { $value } · { $third }
ann-modbus-exception-11-full = { $value }: Funktion { $second } fehlgeschlagen: Gateway-Ziel antwortet nicht
ann-modbus-exception-11 = Gateway-Ziel antwortet nicht
ann-modbus-exception-11-bare = { $value } · { $third }
ann-modbus-exception-other-full = { $value }: Funktion { $second } fehlgeschlagen: Ausnahme { $third }
ann-modbus-exception-other = Ausnahme { $third }
ann-modbus-exception-other-bare = { $value } · { $third }
ann-modbus-short-full = { $value } Bytes: zu kurz
ann-modbus-short = Zu kurz
ann-modbus-short-bare = { $value }
ann-modbus-long = Mehr als 256 Bytes
ann-modbus-incomplete = Unvollständige Nachricht
ann-modbus-error-crc = Prüfwert { $value }, erwartet { $second }
ann-modbus-error-line = Byte auf der Leitung beschädigt
ann-modbus-error-mismatch = Die Antwort passt nicht zur Anfrage
ann-modbus-error-no-answer = Keine Antwort
ann-modbus-error-not-bytes = Der Rahmen ist nicht 8 Bit breit
ann-modbus-error-bad-layout = Die Daten passen nicht zur Funktion

### Decoders: menu, panel and the selected annotation
menu-decoders = Decoder
menu-decoders-add = Decoder hinzufügen
menu-decoders-previous = Vorherige Annotation
menu-decoders-next = Nächste Annotation
menu-decoders-goto = Zur ausgewählten Annotation
panel-decoders = Decoder
decoders-add = Decoder hinzufügen
decoders-empty = Noch keine Decoder. Fügen Sie einen hinzu, um zu sehen, was die Signale sagen.
decoders-need-capture = Nehmen Sie zuerst Signale auf oder öffnen Sie welche.
decoder-state-waiting = Wartet
decoder-state-running = Läuft
decoder-state-finished = Fertig
decoder-state-cancelled = Abgebrochen
decoder-state-failed = Fehlgeschlagen
decoder-needs-channels = Wählen Sie die Kanäle, um das Decodieren zu starten.
decoder-needs-inputs = Wählen Sie die Dekoder, aus denen gelesen wird, um das Decodieren zu starten.
decoder-input-none = — keiner —
decoder-channel-none = (keiner)
decoder-channel-unavailable = { $name } (nicht aufgezeichnet)
decoder-channel-group-constants = Konstanten
decoder-channel-group-physical = Kanäle
decoder-channel-group-instance = { $name } · { $prefix }
channel-picker-unassigned = nicht zugewiesen
channel-picker-filter = Zum Filtern tippen
channel-picker-pick = Eine Spur in der Signalansicht wählen (Escape bricht ab)
decoder-bus-remove-line = Letzte Leitung entfernen
decoder-bus-fill-following = Mit den folgenden Kanälen füllen
decoder-bus-fill-names = Nach Namen füllen
channel-picker-no-match = Kein Kanal passt
channel-picker-used-by = belegt durch { $name }
channel-picker-recognised = am Namen erkannt
decoder-channels-unrecorded = Ein Kanal dieses Dekoders wird nicht aufgezeichnet, daher läuft der Dekoder nicht.
decoder-annotations = Annotationen: { $number }
decoder-incomplete = Unvollständige Ergebnisse

### Decoders: the simulation of signals that are valid for a decoder
decoder-generator-errors = Absichtlich Fehler in die simulierten Signale einbauen
decoder-generator-rate = Etwa jedes so viele Byte wird abgebrochen

### Decoders: running, cancelling and the memory limit
decoder-cancel = Abbrechen
# The button in the header of a decoder that opens the list of the channels it publishes.
settings-decoder-memory = Speicherlimit der Decoder-Ergebnisse
settings-decoder-memory-note = Gilt für alle Decoder zusammen und für den nächsten Durchlauf.

### Decoders: stacking
decoder-source = Liest von
decoder-source-capture = Die Aufnahme
dialog-remove-decoder-title = Decoder entfernen
dialog-remove-decoder-body = Andere Decoder lesen von diesem. Wenn Sie ihn entfernen, werden auch diese entfernt. Die Aufnahme ist nicht betroffen.
dialog-remove-decoder-confirm = Alle entfernen

### Decoders: saving and opening
notice-decoders-newer = Diese Datei enthält Decoder einer neueren Version der Anwendung. Sie bleiben unverändert erhalten und werden nicht angezeigt; die Aufnahme wird normal geöffnet.
notice-layout-newer = Diese Datei enthält Signalhöhen, die von einer neueren Version der Anwendung gespeichert wurden. Sie bleiben unverändert erhalten und werden nicht angezeigt; die Aufnahme wird mit automatischen Höhen geöffnet.
notice-virtual-lanes-newer = Die in dieser Datei gezeigten virtuellen Kanäle stammen aus einer neueren Version und werden nicht gezeigt. Sie bleiben unverändert in der Datei.
notice-virtual-lanes-dropped = Gezeigte virtuelle Kanäle, deren Decoder oder Kanal in dieser Datei fehlt: { $text }. Sie werden nicht gezeigt.
notice-buses-newer = Die Busse in dieser Datei stammen aus einer neueren Version und werden nicht gezeigt. Sie bleiben unverändert in der Datei.
notice-buses-changed = Busse, die nicht wie gespeichert wiederhergestellt werden konnten: { $text }. Fehlende Leitungen wurden entfernt, und ein Bus, den die Kanalnamen nicht mehr bilden oder der weniger als zwei Leitungen hat, wurde aufgelöst.
notice-buses-decoder-removed = Der entfernte Decoder hat seine Kanäle aus diesen Bussen genommen: { $text }. Ein Bus mit weniger als zwei Leitungen wurde aufgelöst.
notice-source-removed = { $text } wurde entfernt: Bei den Decodern, die seine Kanäle lasen, sind diese Rollen jetzt leer. Wählen Sie andere Kanäle dafür.
notice-outputs-removed = Eine Formel, die andere Decoder lesen, gibt es nicht mehr, deshalb haben sie diesen Kanal verloren: { $text }. Wählen Sie andere Kanäle für sie.
notice-channel-names-cleared = Einige Kanalnamen dieser Datei sind nicht mehr erlaubt (ein doppelter Name oder einer mit Punkt), deshalb zeigen diese Kanäle ihre Standardbezeichnung: { $text }. Benennen Sie sie bei Bedarf um.
notice-results-outdated = Die gespeicherten Ergebnisse dieser Decoder stammen von einer früheren Version, deshalb werden sie neu dekodiert: { $text }.
settings-save-decoder-results = Decodierte Ergebnisse mit der Sitzung speichern
settings-save-decoder-results-note = Die Datei wird größer. Ohne dies laufen die Decoder beim Öffnen der Datei erneut.

### Tabs
tabs-capture = Aufnahme
tabs-unsaved-capture = { $rate }, { $length }
tabs-untitled = Unbenannt { $number }
tabs-keep = Diese Aufnahme in einem eigenen Tab behalten
tabs-close = Schließen
tabs-clear = Leeren
tabs-copy = Kopieren nach
tabs-copy-decoders = Decoder
tabs-copy-channels = Kanaleinstellungen
tabs-copy-all = Alle Einstellungen
tabs-locked = Tabs können nicht gewechselt werden, während eine Aufnahme oder ein Dateivorgang läuft
notice-tab-restore-failed = Ein Tab der letzten Sitzung konnte nicht wiederhergestellt werden und wird leer angezeigt: { $text }
dialog-close-tab-title = Tab schließen?
dialog-close-tab-body = Der Tab „{ $text }“ wurde nicht gespeichert. Was möchten Sie damit tun?
dialog-close-failed-title = Tabs konnten nicht behalten werden
dialog-close-failed-body = Diese Tabs konnten für den nächsten Start nicht behalten werden: { $text }. Speichern Sie sie in Dateien, schließen Sie trotzdem und verlieren Sie sie, oder gehen Sie zurück.
dialog-close-anyway = Trotzdem schließen
dialog-overwrite-open-title = Geöffnete Datei ersetzen?
dialog-overwrite-open-body = Die Datei „{ $text }“ ist in einem anderen Tab geöffnet. Beim Speichern wird sie ersetzt; jener Tab zeigt weiterhin seine eigenen Daten.
dialog-overwrite-open-confirm = Ersetzen

notice-unknown-option = Diese Befehlszeilenoptionen sind unbekannt und wurden ignoriert: { $text }. Die in der Befehlszeile genannten Dateien werden trotzdem geöffnet.
status-files-waiting = { $count ->
    [one] 1 Datei wartet
   *[other] { FORMAT_NUMBER($count) } Dateien warten
}
instance-unreachable-title = Logic Analyzer läuft bereits
instance-unreachable-body = Logic Analyzer läuft bereits, antwortet aber nicht, daher konnte die Datei dort nicht geöffnet werden. Wechseln Sie zu seinem Fenster oder schließen Sie es (oder beenden Sie es im Task-Manager) und versuchen Sie es erneut.
decoder-pcf8574-name = I2C-Port-Expander
decoder-pcf8574-description = Liest die Ergebnisse eines I2C-Decoders und verfolgt die acht Pins P0 bis P7 eines PCF8574 oder PCF8574A: Jedes an den Baustein geschriebene Byte setzt sie, jedes gelesene Byte zeigt sie. Die Pins sind virtuelle Kanäle, die andere Decoder lesen können.
decoder-pcf8574-chip = Baustein
decoder-pcf8574-chip-pcf8574 = PCF8574 (0x20–0x27)
decoder-pcf8574-chip-pcf8574a = PCF8574A (0x38–0x3F)
decoder-pcf8574-address = Adresspins A2 A1 A0
decoder-parallel-name = Paralleler Bus
decoder-parallel-description = Liest einen parallelen Bus (Daten- und Adressleitungen, Lese- und Schreibstrobes, Chip-Select und Steuerleitungen): ein Zyklus an jeder abtastenden Flanke eines Strobes, mit Richtung, Adresse und Daten. Eine Vorgabe setzt die Pegel und Flanken eines bekannten Busses und findet seine Leitungen an ihren Namen.
decoder-logic-name = Logische Ausdrücke
decoder-logic-description = Berechnet Kanäle aus Kanälen mit Formeln in einer Teilmenge von VHDL (and, or, xor, not, Ausschnitte, Vergleiche, when … else). Jeder Ausgang ist ein Kanal, der als Spur gezeigt und von anderen Decodern gelesen werden kann; die Eingänge werden an ihren Namen gefunden.
decoder-logic-option-formulas = Formeln
logic-apply = Anwenden
logic-inputs = Eingänge
logic-not-applied = Änderungen nicht übernommen
logic-input-name = Name des neuen Eingangs
logic-input-add = Eingang hinzufügen
logic-input-name-invalid = Kein Name, den die Formeln verwenden können: ein lateinischer Buchstabe, dann Buchstaben, Ziffern und einzelne Unterstriche, höchstens 16 Zeichen, und kein reserviertes Wort.
logic-input-name-taken = Ein anderer Eingang oder ein Ausgang hat diesen Namen.
logic-input-rename = Umbenennen in…
logic-input-remove = Eingang entfernen
logic-input-to-choose = Noch zu wählen: Nichts wird berechnet, bis jede Leitung einen Kanal hat.
logic-error-syntax = Erwartet { $expected ->
    [value] ein Wert
    [name] ein Name
    [number] eine Zahl
    [bit] '0' oder '1'
    [assign] „<=“
    [semicolon] „;“
    [close] „)“
    [else] „else“
    [downto] „downto“
    [quote] „"“
   *[formula] eine Formel
}, gefunden { $at ->
    [end] das Ende des Textes
    [line-end] das Ende der Zeile
   *[token] „{ $found }“
}.
logic-error-mixed = „{ $first }“ und „{ $second }“ brauchen Klammern, die zeigen, was zuerst gilt.
logic-error-chain = „{ $operator }“ kann nicht verkettet werden: Klammern setzen.
logic-error-reserved = „{ $name }“ ist ein reserviertes Wort und kann kein Name sein.
logic-error-name = „{ $name }“ ist kein gültiger Name: ein lateinischer Buchstabe, dann Buchstaben, Ziffern und einzelne Unterstriche, höchstens 16 Zeichen.
logic-error-bits = { $text } ist keine gültige Bitfolge: 1 bis 32 Bits aus 0 und 1 oder Hexadezimalziffern nach x.
logic-error-downto = Die Indizes von hoch nach niedrig mit „downto“ schreiben.
logic-error-index = { $name }({ $index }) liegt außerhalb des Eingangs, der { $width } Leitungen hat.
logic-error-width = Die Seiten haben { $left } und { $right } Bits: Werte gleicher Breite vergleichen.
logic-error-not-bit = „{ $name }“ hat mehrere Leitungen: eine mit einem Index wählen oder mit einer Bitfolge vergleichen.
logic-error-twice = „{ $name }“ wird zweimal zugewiesen.
logic-error-order = „{ $name }“ wird vor seiner Formel verwendet: diese Formel nach oben verschieben.
logic-error-input-output = „{ $name }“ ist der Name eines Eingangs und kann kein Ausgang sein.
logic-error-too-many = Grenze von { $limit } überschritten: höchstens 32 Ausgänge, 32 Leitungen in einem Eingang und 96 Eingangsleitungen insgesamt.
logic-error-too-deep = Tiefer als { $limit } verschachtelt: die Formel aufteilen.
logic-error-too-long = Der Text ist länger als { $limit } Bytes.
logic-error-more = Weitere nicht angezeigte Probleme: { $count }.
decoder-parallel-bus-d = Daten (D)
decoder-parallel-bus-a = Adresse (A, optional)
decoder-parallel-signal-rd = Lesestrobe (RD, optional)
decoder-parallel-signal-wr = Schreibstrobe (WR, optional)
decoder-parallel-signal-iord = E/A-Lesestrobe (IORD, optional)
decoder-parallel-signal-iowr = E/A-Schreibstrobe (IOWR, optional)
decoder-parallel-signal-e = Enable-Strobe (E, optional)
decoder-parallel-signal-psen = Programmspeicher-Freigabe (PSEN, optional)
decoder-parallel-signal-ale = Adress-Latch-Freigabe (ALE, optional)
decoder-parallel-signal-rw = Lesen/Schreiben (R/W, optional)
decoder-parallel-signal-cs = Chip-Select (CS, optional)
decoder-parallel-signal-io-m = E/A oder Speicher (IO/M, optional)
decoder-parallel-signal-rs = Registerauswahl (RS, optional)
decoder-parallel-signal-ready = Bereit (READY, optional)
decoder-parallel-option-preset = Vorgabe
decoder-parallel-preset-none = Keine
decoder-parallel-preset-memory = Speicher (RD, WR, CS aktiv low)
decoder-parallel-preset-i8080 = Intel 8080 (IO/M)
decoder-parallel-preset-m6800 = Motorola 6800 (E, R/W)
decoder-parallel-preset-i8051 = Intel 8051 (ALE, PSEN, AD)
decoder-parallel-preset-multibus = Multibus (XACK)
decoder-parallel-preset-hd44780 = HD44780-Display, direkt angeschlossen
decoder-parallel-preset-hd44780-backpack = HD44780-Display über ein PCF8574-Modul
decoder-parallel-option-rd-level = Aktiver Pegel von RD
decoder-parallel-option-wr-level = Aktiver Pegel von WR
decoder-parallel-option-iord-level = Aktiver Pegel von IORD
decoder-parallel-option-iowr-level = Aktiver Pegel von IOWR
decoder-parallel-option-psen-level = Aktiver Pegel von PSEN
decoder-parallel-option-e-level = Aktiver Pegel von E
decoder-parallel-option-ale-level = Aktiver Pegel von ALE
decoder-parallel-option-cs-level = Aktiver Pegel von CS
decoder-parallel-option-rd-edge = Abtastflanke von RD
decoder-parallel-option-wr-edge = Abtastflanke von WR
decoder-parallel-option-iord-edge = Abtastflanke von IORD
decoder-parallel-option-iowr-edge = Abtastflanke von IOWR
decoder-parallel-option-psen-edge = Abtastflanke von PSEN
decoder-parallel-option-e-edge = Abtastflanke von E
decoder-parallel-option-rw-read = R/W-Pegel beim Lesen
decoder-parallel-option-io-m-io = IO/M-Pegel für E/A
decoder-parallel-option-settle = Einschwingzeit ohne Strobes (Samples)
decoder-parallel-choice-low = Low
decoder-parallel-choice-high = High
decoder-parallel-choice-end = Ende des Impulses
decoder-parallel-choice-start = Beginn des Impulses
ann-parallel-write-max = S { $value }
ann-parallel-write-full = S { $second }
ann-parallel-write = S { $third }
ann-parallel-write-bare = S
ann-parallel-read-max = L { $value }
ann-parallel-read-full = L { $second }
ann-parallel-read = L { $third }
ann-parallel-read-bare = L
ann-parallel-cycle-max = { $value }
ann-parallel-cycle-full = { $second }
ann-parallel-cycle = { $third }
ann-parallel-cycle-bare = ?
ann-parallel-unstable = nicht stabil: { $value }
ann-parallel-overlap = Lese- und Schreibstrobe gleichzeitig
ann-pcf8574-write-full = 0x{ $value } · { $second }
ann-pcf8574-write = 0x{ $value }
ann-pcf8574-write-bare = { $value }
ann-pcf8574-read-long = gelesen 0x{ $value } · { $second }
ann-pcf8574-read = L { $value }
ann-pcf8574-nak-long = nicht bestätigt
ann-pcf8574-nak = NAK
# Das Kontextmenü einer Spur und die Kopfzeile eines Busses (Spezifikation 028).
lane-menu-make-bus = Bus bilden
lane-menu-show-value = Als Wert anzeigen
lane-menu-show-lines = Als Leitungen anzeigen
lane-menu-fold = Einklappen
lane-menu-unfold = Ausklappen
lane-menu-rename-bus = Umbenennen
lane-menu-ungroup = Gruppierung aufheben
bus-missing = { $count ->
    [one] fehlende Leitung: { $text }
   *[other] fehlende Leitungen: { $text }
}
# Die Ablehnungen der Namensregel von Bussen, mit dem Kanal (Spezifikation 028).
refused-bus-repeat = Der Kanal { $text } hat dieselbe Nummer wie eine andere Leitung des Busses. Wählen Sie Leitungen mit verschiedenen Nummern. Es wurde nichts geändert.
refused-bus-other-prefix = Der Name des Kanals { $text } beginnt nicht wie die Namen der anderen Leitungen. Wählen Sie Leitungen mit gemeinsamem Präfix, etwa D0 bis D7. Es wurde nichts geändert.
refused-bus-no-number = Der Name des Kanals { $text } endet nicht mit einer Zahl. Wählen Sie Leitungen, deren Namen eine Nummer tragen, etwa D0 bis D7, oder benennen Sie den Kanal um. Es wurde nichts geändert.
refused-bus-in-bus = Der Kanal { $text } ist bereits eine Leitung eines Busses. Wählen Sie andere Leitungen oder lösen Sie zuerst diesen Bus auf. Es wurde nichts geändert.
refused-bus-too-wide = Die Leitungen bis zum Kanal { $text } umfassen mehr als 32 Nummern. Wählen Sie Leitungen, die höchstens 32 Nummern umfassen. Es wurde nichts geändert.
refused-bus-too-few = Ein Bus braucht mindestens zwei Leitungen, und neben dem Kanal { $text } liegt keine Leitung mit demselben Präfix. Wählen Sie die Leitungen aus, die gruppiert werden sollen, oder benennen Sie die Kanäle um. Es wurde nichts geändert.
channel-picker-group-buses = Busse
channel-picker-bus-lines = { $count ->
    [one] { FORMAT_NUMBER($count) } Leitung
   *[other] { FORMAT_NUMBER($count) } Leitungen
}
notice-bus-lines-left-out = Der Bus hat mehr Leitungen, als der Decoder liest; diese wurden ausgelassen: { $text }.
