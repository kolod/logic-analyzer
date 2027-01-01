### status: draft
### Maschinell übersetzter Entwurf; muss von einer Person mit Deutsch als Muttersprache geprüft werden.
### Die Schlüssel entsprechen den englischen Texten (`en/errors.ftl`).

error-unexpected = Etwas Unerwartetes ist schiefgegangen (Code { $code }). Bitte versuchen Sie es erneut; wenn es weiterhin passiert, melden Sie es mit der Protokolldatei.

### Geräte

error-device-busy = Dieses Gerät wird bereits von einer anderen Aufnahme verwendet. Beenden Sie diese Aufnahme oder wählen Sie ein anderes Gerät.
error-device-disconnected = Die Verbindung zum Gerät wurde getrennt. Alles bisher Aufgenommene bleibt erhalten. Verbinden Sie das Gerät erneut und starten Sie eine neue Aufnahme.
error-device-driver_error = Das Gerät hat einen Fehler gemeldet und die Aufnahme wurde beendet. Alles bisher Aufgenommene bleibt erhalten. Trennen Sie das Gerät, verbinden Sie es erneut und versuchen Sie es noch einmal.
error-device-driver_panic = Der Treiber dieses Geräts wurde unerwartet beendet. Alles bisher Aufgenommene bleibt erhalten. Verbinden Sie das Gerät erneut und versuchen Sie es noch einmal; wenn es weiterhin passiert, melden Sie es mit der Protokolldatei.
error-device-invalid_capabilities = Das Gerät hat sich so beschrieben, dass das Programm es nicht verwenden kann; es steht daher nicht zur Verfügung. Verbinden Sie es erneut; besteht das Problem weiter, melden Sie es mit der Protokolldatei.
error-device-invalid_capture_length = Die gewünschte Aufnahmelänge ist mit diesem Gerät nicht möglich. Wählen Sie eine kürzere Länge oder ein anderes Gerät.
error-device-invalid_channel = Die gewählten Kanäle sind an diesem Gerät nicht vorhanden. Wählen Sie Kanäle, die das Gerät hat.
error-device-invalid_state = Diese Aktion ist im Moment nicht möglich. Warten Sie, bis der laufende Vorgang beendet ist, und versuchen Sie es erneut.
error-device-memory_budget = Eine Aufnahme dieser Länge passt möglicherweise nicht in den Speicher. Wählen Sie eine kürzere Aufnahme oder erlauben Sie dem Programm, mehr Speicher zu verwenden.
error-device-not_found = Das Gerät ist nicht angeschlossen oder nicht mehr verfügbar. Prüfen Sie die Verbindung und aktualisieren Sie die Geräteliste.
error-device-transport = Die Kommunikation mit dem Gerät ist fehlgeschlagen. Alles bisher Aufgenommene bleibt erhalten. Prüfen Sie Kabel und USB-Anschluss und versuchen Sie es dann erneut.
error-device-trigger_timeout = Die Triggerbedingung ist nicht rechtzeitig eingetreten, deshalb wurde die Aufnahme nicht gestartet. Prüfen Sie die Triggereinstellungen und das Signal oder nehmen Sie ohne Trigger auf.
error-device-unresponsive = Das Gerät antwortet nicht mehr. Alles bisher Aufgenommene bleibt erhalten. Trennen Sie es, verbinden Sie es erneut und versuchen Sie es noch einmal.
error-device-unsupported_sample_rate = Dieses Gerät kann nicht mit der gewählten Abtastrate aufnehmen. Wählen Sie eine der Raten, die das Gerät anbietet.
error-device-unsupported_trigger = Dieses Gerät unterstützt den gewählten Trigger nicht. Wählen Sie einen Trigger, den das Gerät anbietet, oder nehmen Sie ohne Trigger auf.
error-device-unsupported_bursts = Dieses Gerät unterstützt nicht so viele Aufnahmen hintereinander (Bursts). Verringern Sie die Anzahl der Bursts oder nehmen Sie einmal auf.

### Sitzungsdateien

error-session-cancelled = Der Vorgang wurde abgebrochen. Es wurde nichts geändert.
error-session-damaged = Die Sitzungsdatei ist beschädigt und kann nicht geöffnet werden. Wenn Sie eine Sicherungskopie der Datei haben, öffnen Sie stattdessen diese.
error-session-inconsistent = Die Sitzungsdatei enthält widersprüchliche Daten und kann nicht geöffnet werden. Wenn Sie eine Sicherungskopie der Datei haben, öffnen Sie stattdessen diese.
error-session-internal = Beim Verarbeiten der Sitzungsdatei ist im Programm ein unerwartetes Problem aufgetreten. Bitte versuchen Sie es erneut; wenn es weiterhin passiert, melden Sie es mit der Protokolldatei.
error-session-decoders_dropped = Die Decoder in dieser Datei wurden mit einer früheren Programmversion eingerichtet und können nicht gelesen werden, deshalb wurde die Datei ohne sie geöffnet. Die Aufzeichnung, die Ansicht und die Markierungen bleiben erhalten. Fügen Sie die Decoder bei Bedarf erneut hinzu.
error-session-invalid_input = Der Dateiname oder der Speicherort kann nicht verwendet werden. Wählen Sie einen anderen Dateinamen oder Ordner.
error-session-io_read = Die Sitzungsdatei konnte nicht gelesen werden. Prüfen Sie, ob die Datei existiert und ob Sie sie öffnen dürfen, und versuchen Sie es dann erneut.
error-session-io_write = Die Sitzungsdatei konnte nicht gespeichert werden. Ihre vorhandene Datei wurde nicht verändert. Prüfen Sie, ob genügend Speicherplatz frei ist und ob Sie in den Ordner schreiben dürfen, oder wählen Sie einen anderen Speicherort.
error-session-memory_budget = Diese Sitzung ist zu groß, um sie mit der aktuellen Speichergrenze zu öffnen. Erlauben Sie dem Programm, mehr Speicher zu verwenden, oder öffnen Sie eine kleinere Datei.
error-session-not_a_session = Diese Datei ist keine Sitzungsdatei dieses Programms. Wählen Sie eine Datei, die mit ihm gespeichert wurde.
error-session-too_large = Diese Sitzungsdatei ist größer, als das Programm zulässt. Öffnen Sie eine kleinere Datei.
error-session-truncated = Die Sitzungsdatei ist unvollständig, wahrscheinlich weil sie beim Kopieren oder Speichern abgeschnitten wurde. Wenn Sie eine Sicherungskopie haben, öffnen Sie stattdessen diese.
error-session-unknown_critical_section = Diese Sitzungsdatei benötigt eine neuere Version des Programms. Aktualisieren Sie das Programm, um sie zu öffnen.
error-session-unsupported_version = Diese Sitzungsdatei wurde mit einer neueren Version des Programms erstellt. Aktualisieren Sie das Programm, um sie zu öffnen.
error-session-worker_failed = Das Speichern oder Öffnen der Sitzung wurde unerwartet beendet. Ihre Daten im Programm wurden nicht verändert. Bitte versuchen Sie es erneut; wenn es weiterhin passiert, melden Sie es mit der Protokolldatei.

### Speicherung der aufgenommenen Signale

error-storage-channel_out_of_range = Dieser Kanal existiert in dieser Aufnahme nicht. Wählen Sie einen Kanal, den die Aufnahme hat.
error-storage-chunk_empty = Das Gerät hat einen leeren Datenblock geliefert. Versuchen Sie es erneut; wenn es weiterhin passiert, melden Sie es mit der Protokolldatei.
error-storage-chunk_out_of_order = Daten sind in falscher Reihenfolge eingetroffen, deshalb wurde die Aufnahme beendet. Alles bisher Aufgenommene bleibt erhalten. Versuchen Sie es erneut; wenn es weiterhin passiert, melden Sie es mit der Protokolldatei.
error-storage-derived_out_of_order = Der Decoder hat das Signal eines virtuellen Kanals in falscher Reihenfolge erzeugt, deshalb wurde dieser Teil nicht übernommen. Die Aufnahme bleibt unverändert. Bitte melden Sie es mit der Protokolldatei.
error-storage-chunk_too_large = Das Gerät hat auf einmal mehr Daten geliefert, als das Programm annimmt. Versuchen Sie es mit einer niedrigeren Abtastrate erneut.
error-storage-closed = Die Aufnahme ist bereits beendet und kann keine weiteren Daten aufnehmen. Starten Sie eine neue Aufnahme.
error-storage-internal = Beim Speichern der Aufnahme ist im Programm ein unerwartetes Problem aufgetreten. Alles bisher Aufgenommene bleibt erhalten. Bitte melden Sie es mit der Protokolldatei.
error-storage-invalid_channel_count = Die Anzahl der Kanäle wird nicht unterstützt. Wählen Sie zwischen 1 und 32 Kanälen.
error-storage-invalid_gap = Eine Lücke in der Aufnahme wurde fehlerhaft beschrieben. Alles bisher Aufgenommene bleibt erhalten. Bitte melden Sie es mit der Protokolldatei.
error-storage-invalid_limits = Die Speicher- oder Größenbegrenzungen sind ungültig. Öffnen Sie die Einstellungen und geben Sie gültige Werte ein.
error-storage-invalid_pixels = Die Ansicht konnte in dieser Breite nicht gezeichnet werden. Ändern Sie die Fenstergröße oder den Zoom und versuchen Sie es erneut.
error-storage-cancelled = Der Vorgang wurde abgebrochen. Es wurde nichts geändert.
error-storage-invalid_restore = Die gespeicherte Aufnahme hält die Regeln für Aufnahmen nicht ein und kann nicht geöffnet werden. Wenn Sie eine Sicherungskopie der Datei haben, öffnen Sie stattdessen diese.
error-storage-invalid_sample_rate = Die Abtastrate muss größer als null sein. Geben Sie eine gültige Abtastrate ein.
error-storage-invalid_window = Der anzuzeigende Teil der Aufnahme ist ungültig. Wählen Sie einen Bereich, dessen Anfang vor seinem Ende liegt.
error-storage-memory_limit = Die Aufnahme hat die Speichergrenze erreicht und wurde beendet. Alles bisher Aufgenommene bleibt erhalten. Speichern Sie sie und erhöhen Sie dann die Speichergrenze oder nehmen Sie weniger Daten auf.
error-storage-position_overflow = Die Aufnahme wurde länger, als das Programm verarbeiten kann, und wurde beendet. Alles bisher Aufgenommene bleibt erhalten. Speichern Sie sie und nehmen Sie in kürzeren Abschnitten auf.

### Anwendung und Einstellungen

error-host-settings_unreadable = Die Einstellungsdatei konnte nicht gelesen werden, daher gelten die Standardeinstellungen. Prüfen Sie, ob Sie die Datei lesen dürfen; Ihre Auswahl wird wieder gespeichert, sobald Sie etwas ändern.
error-host-settings_invalid = Die Einstellungsdatei ist beschädigt oder stammt aus einer anderen Version, daher gelten die Standardeinstellungen. Wählen Sie Ihre Einstellungen erneut; sie werden gespeichert, sobald Sie etwas ändern.
error-host-settings_write = Ihre Einstellungen konnten nicht gespeichert werden und gehen beim Schließen des Programms verloren. Prüfen Sie, ob der Einstellungsordner existiert und ob Sie darin schreiben dürfen.
error-host-view_invalid = Die gespeicherte Ansicht dieser Sitzung (Kanalnamen, Farben und Markierungen) konnte nicht wiederhergestellt werden, daher werden die Standardwerte angezeigt. Die aufgenommenen Signale sind nicht betroffen. Wählen Sie Namen und Farben erneut, wenn Sie sie brauchen.
error-host-layout_invalid = Die gespeicherten Signalhöhen dieser Sitzung konnten nicht wiederhergestellt werden, daher werden die automatischen Höhen gezeigt. Die aufgezeichneten Signale sind nicht betroffen. Wählen Sie die Höhen bei Bedarf neu.
error-host-virtual_lanes_invalid = Die in dieser Sitzung als Signale gezeigten virtuellen Kanäle konnten nicht wiederhergestellt werden und werden nicht gezeigt. Die aufgezeichneten Signale und die Decoder sind nicht betroffen. Zeigen Sie sie bei Bedarf über das Menü des Decoders erneut an.
error-host-buses_invalid = Die Busse dieser Sitzung konnten nicht wiederhergestellt werden, daher werden die Kanäle einzeln angezeigt. Die aufgezeichneten Signale und die Decoder sind nicht betroffen. Legen Sie die Busse bei Bedarf neu an.
error-host-render_failed = Die Signale konnten nicht gezeichnet werden. Die Aufnahme ist nicht betroffen und lässt sich weiterhin speichern. Ändern Sie den Zoom oder die Fenstergröße; wenn das Problem bestehen bleibt, melden Sie es mit der Protokolldatei.
error-host-internal = Beim Ausführen Ihres Befehls ist ein unerwartetes Problem aufgetreten, und der Befehl wurde nicht ausgeführt. Ihre Aufnahme ist nicht betroffen. Versuchen Sie es erneut; wenn das Problem bestehen bleibt, melden Sie es mit der Protokolldatei.
error-host-invalid_command = Diese Aktion ist im Moment nicht möglich. Warten Sie, bis der aktuelle Vorgang beendet ist, und versuchen Sie es erneut.

# Decoders: faults, refused choices and the saved decoder setup.
error-decoder-failed = Ein Decoder wurde mit einem Fehler beendet. Die bis dahin erzeugten Annotationen bleiben erhalten und sind als unvollständig markiert. Ändern Sie seine Einstellungen oder starten Sie ihn erneut; die Aufnahme ist nicht betroffen.
error-decoder-panicked = Ein Decoder ist unerwartet ausgefallen. Die bis dahin erzeugten Annotationen bleiben erhalten und sind als unvollständig markiert. Starten Sie ihn erneut; wenn das Problem bestehen bleibt, melden Sie es mit der Protokolldatei. Die Aufnahme ist nicht betroffen.
error-decoder-not_responding = Ein Decoder antwortet nicht mehr und wurde aufgegeben. Was er zuvor erzeugt hat, bleibt erhalten und ist als unvollständig markiert. Starten Sie ihn erneut oder entfernen Sie ihn; die Aufnahme ist nicht betroffen.
error-decoder-memory_limit = Die Decoder-Ergebnisse haben das Speicherlimit erreicht, deshalb wurde das Decodieren beendet. Alles bisher Gefundene bleibt erhalten und ist als unvollständig markiert. Entfernen Sie andere Decoder oder erhöhen Sie das Limit in den Einstellungen.
error-decoder-annotation_limit = Ein Decoder hat das Limit für die Anzahl der Annotationen erreicht und wurde beendet. Alles bisher Gefundene bleibt erhalten und ist als unvollständig markiert. Decodieren Sie einen kürzeren Teil der Aufnahme oder wählen Sie strengere Einstellungen.
error-decoder-invalid_output = Ein Decoder hat einige ungültige Ergebnisse erzeugt. Sie wurden übersprungen; die gültigen Ergebnisse werden angezeigt. Wenn das Problem bestehen bleibt, melden Sie es mit der Protokolldatei.
error-decoder-invalid_setup = Diese Einstellung ist für diesen Decoder nicht gültig, deshalb wurde nichts geändert. Wählen Sie einen anderen Kanal oder Wert.
error-decoder-stack_cycle = Diese Auswahl würde Decoder im Kreis voneinander abhängig machen, deshalb wurde nichts geändert. Wählen Sie eine andere Quelle.
error-decoder-stack_incompatible = Dieser Decoder kann die Ergebnisse des gewählten Decoders nicht lesen, deshalb wurde nichts geändert. Wählen Sie eine andere Quelle.
error-decoder-stack_too_deep = Diese Decoder-Kette wäre zu lang, deshalb wurde nichts geändert. Verwenden Sie eine kürzere Kette.
error-decoder-too_many_instances = Das Limit für Decoder pro Aufnahme ist erreicht, deshalb wurde kein Decoder hinzugefügt. Entfernen Sie zuerst einen.
error-decoder-too_many_stuck = Mehrere Decoder antworten nicht mehr und hängen noch, deshalb wird kein neues Decodieren gestartet. Starten Sie die Anwendung neu, um sie freizugeben; die Aufnahme ist nicht betroffen.
error-decoder-section_invalid = Der Decoder-Teil dieser Sitzungsdatei ist beschädigt. Die lesbaren Decoder wurden wiederhergestellt; die Aufnahme und der Rest der Sitzung sind nicht betroffen.
error-decoder-unknown_decoder = Diese Sitzung verwendet einen Decoder, den diese Version der Anwendung nicht hat. Er wurde übersprungen und der Rest der Sitzung wurde wiederhergestellt.
error-decoder-options_skipped = Einige gespeicherte Decoder-Optionen wurden nicht verstanden und übersprungen, deshalb gelten dafür die Standardwerte. Prüfen Sie die Decoder-Einstellungen.
error-decoder-virtual_channel_unknown = Diesen virtuellen Kanal gibt es nicht: Sein Decoder wurde entfernt oder stellt ihn nicht mehr bereit, deshalb wurde nichts geändert. Wählen Sie einen anderen Kanal.
error-decoder-bus_size = Die Leitungen dieses Busses müssen der Reihe nach ab der ersten gewählt werden, bis zur Anzahl, die der Decoder erlaubt, deshalb wurde nichts geändert. Wählen Sie die nächste Leitung oder entfernen Sie die letzte.
error-decoder-source_incomplete = Der Decoder, dessen Kanäle dieser liest, hat vorzeitig aufgehört, deshalb enden die Ergebnisse dort, wo seine Kanäle enden. Prüfen Sie diesen Decoder und starten Sie ihn dann erneut, um den Rest zu dekodieren.
error-decoder-source_removed = Der Decoder, dessen Kanäle dieser las, wurde entfernt, deshalb sind diese Rollen jetzt leer und die Ergebnisse wurden gelöscht. Wählen Sie andere Kanäle, um erneut zu dekodieren.

### WeAct LogicAnalyzer

error-weact-access_denied = Dieses Programm darf den WeAct LogicAnalyzer nicht öffnen. Prüfen Sie, ob die Zugriffsregel (udev) aus der Dokumentation installiert ist, und stecken Sie das Gerät dann aus und wieder ein.
error-weact-driver_missing = Der WeAct LogicAnalyzer verwendet nicht den WinUSB-Treiber und kann deshalb nicht geöffnet werden. Lesen Sie in der Dokumentation nach, wie WinUSB mit Zadig installiert wird, und verbinden Sie das Gerät danach erneut.
error-weact-in_use = Der WeAct LogicAnalyzer wird von einem anderen Programm verwendet. Beenden Sie das andere Programm (zum Beispiel PulseView) und versuchen Sie es erneut.
error-weact-firmware_rejected = Der WeAct LogicAnalyzer hat die Firmware nicht angenommen oder meldet eine Version, die dieses Programm nicht kennt. Ziehen Sie das Gerät ab, verbinden Sie es erneut und versuchen Sie es noch einmal.
error-weact-not_renumerated = Der WeAct LogicAnalyzer ist nach dem Laden der Firmware nicht zurückgekehrt. Ziehen Sie ihn ab, warten Sie einige Sekunden und stecken Sie ihn wieder ein.
error-weact-preparing = Der WeAct LogicAnalyzer wird noch vorbereitet. Warten Sie einen Moment und starten Sie erneut.
error-weact-no_data = Der WeAct LogicAnalyzer hat keine Daten gesendet. Prüfen Sie das USB-Kabel, versuchen Sie einen anderen USB-Anschluss und starten Sie die Aufnahme erneut.
error-weact-stream_stopped = Die Aufnahme wurde vorzeitig beendet, weil der Computer mit dem WeAct LogicAnalyzer nicht Schritt halten konnte. Alles bisher Aufgenommene bleibt erhalten. Versuchen Sie eine niedrigere Abtastrate und vermeiden Sie USB-Hubs und Dockingstationen.
error-weact-firmware_invalid = Die mit diesem Programm gelieferte Firmware für den WeAct LogicAnalyzer ist beschädigt. Bitte installieren Sie die Anwendung neu.
error-rp2350b-access_denied = Dieses Programm darf den seriellen Anschluss des Logikanalysators nicht öffnen. Prüfen Sie, ob Ihr Benutzer serielle Anschlüsse verwenden darf (unter Linux die Gruppe dialout), und schließen Sie das Gerät erneut an.
error-rp2350b-port_busy = Der serielle Anschluss des Logikanalysators wird von einem anderen Programm verwendet. Beenden Sie das andere Programm und versuchen Sie es erneut.
error-rp2350b-not_found = Der Logikanalysator ist nicht mehr da. Prüfen Sie das USB-Kabel, schließen Sie das Gerät erneut an und aktualisieren Sie die Liste.
error-rp2350b-firmware_unsupported = Die Firmware dieses Logikanalysators wird von dieser Version des Programms nicht unterstützt. Aktualisieren Sie die Firmware (Menü Aufnahme, Neustart im Bootloader, dann die neue Firmware-Datei auf das erscheinende Laufwerk kopieren) oder das Programm und versuchen Sie es erneut.
error-rp2350b-request_refused = Der Logikanalysator hat diese Aufnahmeeinstellungen nicht akzeptiert. Prüfen Sie Abtastrate, Trigger und Längen anhand dessen, was das Gerät bietet, und starten Sie erneut.
error-rp2350b-stream_stopped = Die Aufnahme wurde vorzeitig beendet. Alles bisher Aufgenommene bleibt erhalten. Prüfen Sie das USB-Kabel, versuchen Sie einen anderen USB-Anschluss und starten Sie die Aufnahme erneut.
error-rp2350b-protocol = Der Logikanalysator hat eine Antwort gesendet, die dieses Programm nicht versteht. Schließen Sie das Gerät erneut an und versuchen Sie es noch einmal; tritt es wieder auf, aktualisieren Sie die Firmware.
error-rp2350b-timeout = Der Logikanalysator hat nicht rechtzeitig geantwortet. Prüfen Sie das USB-Kabel, schließen Sie das Gerät erneut an und versuchen Sie es noch einmal.
error-rp2350b-disconnected = Der Logikanalysator wurde getrennt. Alles bisher Aufgenommene bleibt erhalten. Schließen Sie das Gerät erneut an und starten Sie neu.
error-rp2350b-chain_incomplete = Eine Platine der Kette von Logikanalysatoren fehlt oder hat nicht geantwortet. Prüfen Sie, ob jede Platine der Kette an einem USB-Anschluss angeschlossen ist, schließen Sie sie erneut an und versuchen Sie es noch einmal.
error-rp2350b-chain_mismatch = Die Platinen der Kette haben unterschiedliche Firmware-Versionen. Aktualisieren Sie die Firmware aller Platinen auf dieselbe Version (Menü Aufnahme, Neustart im Bootloader) und versuchen Sie es erneut.

### mcupro Logic16 clone

error-logic16-access_denied = Das System erlaubt diesem Programm nicht, den mcupro-Logic16-Klon zu öffnen. Prüfen Sie, ob die Zugriffsregel (udev) aus der Dokumentation installiert ist, und stecken Sie das Gerät dann aus und wieder ein.
error-logic16-driver_missing = Der mcupro-Logic16-Klon verwendet nicht den WinUSB-Treiber und kann deshalb nicht geöffnet werden. Lesen Sie in der Dokumentation nach, wie WinUSB mit Zadig installiert wird, und verbinden Sie das Gerät danach erneut.
error-logic16-in_use = Der mcupro-Logic16-Klon wird von einem anderen Programm verwendet. Beenden Sie das andere Programm (zum Beispiel PulseView oder ein anderes Logikanalysator-Programm) und versuchen Sie es erneut.
error-logic16-firmware_invalid = Die mit diesem Programm gelieferte Firmware für den mcupro-Logic16-Klon ist beschädigt. Bitte installieren Sie die Anwendung neu.
error-logic16-not_renumerated = Der mcupro-Logic16-Klon ist nach dem Laden der Firmware nicht zurückgekehrt. Ziehen Sie ihn ab, warten Sie einige Sekunden und stecken Sie ihn wieder ein.
error-logic16-preparing = Der mcupro-Logic16-Klon wird noch vorbereitet. Warten Sie einen Moment und starten Sie erneut.
error-logic16-no_answer = Der mcupro-Logic16-Klon hat nach dem Laden der Firmware nicht geantwortet. Ziehen Sie ihn ab, warten Sie einige Sekunden und stecken Sie ihn wieder ein.
error-logic16-unsupported_board = Diese Logic16-kompatible Platine wird nicht unterstützt: Nur der mcupro-Klon wird unterstützt. Andere Varianten und das Originalgerät können mit diesem Programm nicht verwendet werden.
error-logic16-no_data = Der mcupro-Logic16-Klon hat keine Daten gesendet. Prüfen Sie das USB-Kabel, versuchen Sie einen anderen USB-Anschluss und starten Sie die Aufnahme erneut.
error-logic16-stream_stopped = Die Aufnahme wurde vorzeitig beendet, weil der Computer mit dem mcupro-Logic16-Klon nicht Schritt halten konnte. Alles bisher Aufgenommene bleibt erhalten. Versuchen Sie weniger Kanäle oder eine niedrigere Abtastrate und vermeiden Sie USB-Hubs und Dockingstationen.
error-host-tab_unload_failed = Ein Tab konnte nicht auf dem Datenträger behalten werden und bleibt im Speicher. Prüfen Sie, ob im Datenordner Platz frei ist; das Programm versucht es später erneut.
error-host-tabs_file_damaged = Die Tabs der letzten Sitzung konnten nicht wiederhergestellt werden, daher startet das Programm mit einem leeren Aufnahme-Tab. Selbst gespeicherte Dateien sind nicht betroffen; öffnen Sie sie erneut.
error-channel-name_taken = Dieser Name wird bereits von einem anderen Kanal verwendet (Namen werden ohne Beachtung der Groß-/Kleinschreibung und mit den Standardbezeichnungen unbenannter Kanäle verglichen). Wählen Sie einen anderen Namen.
error-channel-name_has_dot = Ein Kanalname darf keinen Punkt enthalten, da der Punkt in Namen wie pcf8574_1.P0 einen Decoder von seinem Kanal trennt. Wählen Sie einen Namen ohne Punkt.
error-bus-repeat = Zwei Leitungen des Busses haben dieselbe Nummer. Wählen Sie Leitungen mit verschiedenen Nummern. Es wurde nichts geändert.
error-bus-other_prefix = Die Namen der Leitungen haben kein gemeinsames Präfix. Wählen Sie Leitungen mit gemeinsamem Präfix, etwa D0 bis D7. Es wurde nichts geändert.
error-bus-no_number = Der Name einer Leitung endet nicht mit einer Zahl. Wählen Sie Leitungen, deren Namen eine Nummer tragen, etwa D0 bis D7, oder benennen Sie den Kanal um. Es wurde nichts geändert.
error-bus-in_bus = Ein Kanal ist bereits eine Leitung eines Busses. Wählen Sie andere Leitungen oder lösen Sie zuerst diesen Bus auf. Es wurde nichts geändert.
error-bus-too_wide = Die Leitungen umfassen mehr als 32 Nummern. Wählen Sie Leitungen, die höchstens 32 Nummern umfassen. Es wurde nichts geändert.
error-bus-too_few = Ein Bus braucht mindestens zwei Leitungen mit demselben Präfix. Wählen Sie die Leitungen aus, die gruppiert werden sollen, oder benennen Sie die Kanäle um. Es wurde nichts geändert.
error-bus-name_has_dot = Ein Busname darf keinen Punkt enthalten. Wählen Sie einen Namen ohne Punkt.
error-bus-name_taken = Dieser Name wird bereits von einem Kanal oder einem Bus verwendet. Die Groß-/Kleinschreibung zählt: Data und DATA sind verschiedene Namen. Wählen Sie einen anderen Namen.
error-bus-line_rename = Dieser Name würde den Bus brechen, zu dem dieser Kanal gehört. Lösen Sie zuerst den Bus auf und benennen Sie dann den Kanal um. Es wurde nichts geändert.
error-bus-line_moved = Eine Leitung eines Busses wird mit ihrem Bus verschoben. Ziehen Sie stattdessen die Kopfzeile des Busses oder lösen Sie zuerst den Bus auf. Es wurde nichts geändert.
error-bus-line_in_bus = Dieser Kanal ist eine Leitung eines Busses, daher bleibt seine Spur sichtbar. Lösen Sie zuerst den Bus auf und blenden Sie dann den Kanal aus. Es wurde nichts geändert.
error-bus-pick_value_lane = Ein als Wert angezeigter Bus kann nur die erste Leitung eines Busses eines Decoders füllen. Wählen Sie für diese Leitung einen einzelnen Kanal oder zeigen Sie den Bus als Leitungen an. Es wurde nichts geändert.
error-decoder-pick_not_a_channel = Diese Spur zeigt die Ergebnisse eines Decoders, keinen Kanal, deshalb wurde nichts zugewiesen. Klicken Sie auf die Spur eines Kanals oder drücken Sie Escape, um die Auswahl zu beenden.
error-decoder-text_invalid = Der Text enthält Fehler, deshalb wurde nichts geändert. Prüfen Sie die markierten Stellen, korrigieren Sie sie und übernehmen Sie den Text erneut.
error-decoder-input_in_use = Der Eingang wird verwendet, deshalb wurde nichts geändert. Entfernen Sie ihn zuerst aus den Formeln, oder wählen Sie einen Namen, den kein anderer Eingang oder Ausgang hat.
