### status: draft
### Borrador traducido automáticamente; debe revisarlo una persona con el español como lengua materna.

### Aplicación

app-title = Logic Analyzer

### Estado y resultados de la captura

status-idle = En espera
status-capturing = Capturando
status-saving = Guardando
status-loading = Cargando
status-cropping = Eliminando datos
status-closing = Cerrando
status-memory = { $used } / { $limit }
end-reason-completed = Captura completada
end-reason-stopped = Detenida por usted
end-reason-memory-limit = Límite de memoria alcanzado
end-reason-disconnected = Dispositivo desconectado
end-reason-device-error = Error del dispositivo
end-reason-samples-lost = Completada con muestras perdidas
end-reason-loaded = Cargada desde un archivo
notice-device-removed = El dispositivo seleccionado «{ $text }» ya no está disponible; se seleccionó el dispositivo predeterminado.

### Menús

menu-file = Archivo
menu-file-new = Nueva captura
menu-file-close-tab = Cerrar pestaña
menu-file-quit = Salir
menu-capture = Captura
menu-capture-start = Iniciar
menu-capture-stop = Detener
menu-capture-restart-device = Reiniciar el dispositivo
menu-capture-bootloader = Reiniciar en el cargador
menu-capture-keep = Conservar en una pestaña nueva

### Barra de herramientas, vista y diálogos

toolbar-device = Dispositivo
toolbar-rate = Frecuencia de muestreo (Hz)
toolbar-rate-choice = Frecuencia de muestreo
toolbar-seed = Semilla
toolbar-seed-random = aleatoria
toolbar-profile = Señal
profile-sparse = Escasa
profile-normal = Normal
profile-dense = Densa
toolbar-start = Iniciar
toolbar-stop = Detener
status-simulated = Simulado
status-incomplete = Incompleta
status-unsaved = Cambios sin guardar
view-no-capture = Aún no hay captura. Elija un dispositivo y pulse Iniciar.
view-empty = La captura no tiene muestras.
view-cannot-draw = No se pueden dibujar las señales.
channel-default = Canal { $number }
# The short mark of the lane of a virtual channel that is too low for its identifier under the name.
lane-virtual = virt
dialog-unsaved-title = Captura sin guardar
dialog-unsaved-body = La captura no se ha guardado. ¿Qué desea hacer con ella?
dialog-save = Guardar
dialog-discard = Descartar
dialog-cancel = Cancelar

### Vista y canales

menu-view = Vista
menu-view-zoom-in = Acercar
menu-view-zoom-out = Alejar
menu-view-fit = Ver todo
menu-view-start = Ir al inicio
menu-view-end = Ir al final
menu-view-pan-left = Desplazar a la izquierda
menu-view-pan-right = Desplazar a la derecha
menu-view-page-left = Página anterior
menu-view-page-right = Página siguiente
menu-capture-follow = Seguir los datos más recientes
channel-reset = Restablecer

### Mensajes

notice-dismiss = Cerrar
notice-dismiss-all = Cerrar todos
notice-log = Mostrar la carpeta del registro
notice-list = Mensajes
menu-help = Ayuda
menu-help-log = Mostrar la carpeta del registro

### Marcadores y mediciones

menu-markers = Marcadores
menu-markers-place-single = Colocar marcador simple
menu-markers-place-pair = Colocar marcador doble
menu-markers-cancel = Cancelar la colocación
menu-markers-previous = Marcador anterior
menu-markers-next = Marcador siguiente
menu-markers-remove = Quitar marcador
menu-markers-remove-all = Quitar todos los marcadores
menu-markers-snap = Ajustar a las transiciones
panel-markers = Marcadores
marker-single-add = Marcador simple
marker-pair-add = Marcador doble
marker-empty = No hay marcadores. Use los botones de arriba para añadir uno.
marker-placing-single = Haga clic para colocar el marcador. Esc cancela.
marker-placing-pair-first = Haga clic para colocar el primer extremo del par. Esc cancela.
marker-placing-pair-second = Haga clic para colocar el segundo extremo. Esc cancela.
marker-zoomed-in = Se acercó la vista para encontrar el flanco. Vuelve al hacer clic o pulsar Esc.
marker-limit = Se alcanzó el límite de 64 marcadores. Elimine uno para añadir otro.
marker-delete = Eliminar
marker-comment = Comentario
marker-make-pair = Crear un par
marker-join-hint = Haga clic en el segundo marcador simple. Esc cancela.
marker-action-origin = Contar el tiempo desde aquí
marker-action-origin-reset = El tiempo cuenta desde el inicio
marker-action-cut-left = Eliminar datos a la izquierda
marker-action-cut-right = Eliminar datos a la derecha
marker-action-scroll = Ir allí
marker-action-trim = Recortar al par
marker-action-fit = Ajustar la vista al par
marker-action-split = Convertir en dos marcadores simples
marker-cut-disabled-running = No es posible mientras se captura
marker-cut-disabled-nothing = No hay nada que eliminar en ese lado
marker-cut-pair-removed = Se eliminaron los pares que se quedaban con un solo extremo: { $text }.
dialog-crop-title = ¿Eliminar datos?
dialog-crop-left-body = Se eliminarán los datos a la izquierda del marcador: { $lost } ({ $percent } %). Quedarán { $kept }. No se puede deshacer.
dialog-crop-right-body = Se eliminarán los datos a la derecha del marcador: { $lost } ({ $percent } %). Quedarán { $kept }. No se puede deshacer.
dialog-crop-pair-body = Solo se conservarán los datos entre los extremos del par: { $kept }. Se eliminarán { $lost } ({ $percent } %). No se puede deshacer.
dialog-crop-confirm = Eliminar
dialog-cropping = Eliminando datos
marker-colour-0 = Rojo
marker-colour-1 = Ámbar
marker-colour-2 = Verde
marker-colour-3 = Verde azulado
marker-colour-4 = Azul
marker-colour-5 = Violeta
marker-colour-6 = Rosa
marker-colour-7 = Gris
panel-capture = Captura
panel-view-capture = Ajustes de la captura
panel-view-decoders = Decodificadores
panel-view-markers = Marcadores y medidas
capture-length-seconds = Duración (segundos)
capture-length-samples = Muestras: { $count }
capture-length-invalid = Escriba la duración en segundos, por ejemplo 2,5.
capture-length-decimals = Use como máximo nueve cifras decimales.
capture-length-small = Es menos de una muestra con esta frecuencia de muestreo.
capture-length-large = Es más larga de lo que puede ser una captura.
capture-length-no-rate = Primero fije la frecuencia de muestreo.
# El disparador de una captura (se muestra si el dispositivo lo tiene).
trigger-type = Disparador
trigger-none = Sin disparador
trigger-level-low = Nivel: bajo
trigger-level-high = Nivel: alto
trigger-rising = Flanco de subida
trigger-falling = Flanco de bajada
trigger-any = Cualquier flanco
trigger-pattern = Patrón
trigger-fast-pattern = Patrón rápido
trigger-channel = Canal del disparador (primer canal de un patrón)
trigger-pattern-levels = Niveles del patrón, primer canal primero (0 o 1)
capture-pre-trigger = Muestras antes del disparador
capture-after-trigger = Muestras después del disparador: { $count }
capture-bursts = Ráfagas (0 para una captura)
# Cadenas de placas que capturan juntas (se muestran cuando hay una placa encadenable conectada).
chain-title = Cadenas de placas
chain-help = Las placas conectadas entre sí capturan como un solo dispositivo. Elija las placas en orden; la primera es la maestra.
chain-name = Nombre de la cadena
chain-create = Crear la cadena
chain-remove = Quitar
chain-shift = Desfase
chain-master = Maestra
chain-slave = Esclava
chain-no-boards = No hay ninguna placa encadenable libre.
chain-board-missing = (no conectada)
capture-channels = Canales a grabar
capture-channels-all = Todos
capture-channels-none = Ninguno
capture-no-channel = No hay ningún canal elegido: elija al menos uno para empezar.

### Archivos de sesión

menu-file-open = Abrir…
menu-file-save = Guardar
menu-file-save-as = Guardar como…
menu-file-recent = Archivos recientes
menu-file-recent-empty = No hay archivos recientes
menu-file-recent-missing = (falta)
menu-file-recent-remove-missing = Quitar las entradas no disponibles
menu-file-recent-clear = Vaciar la lista
dialog-saving = Guardando la sesión…
dialog-opening = Abriendo la sesión…
dialog-open-title = Abrir una sesión
dialog-save-title = Guardar la sesión
dialog-filter-session = Sesiones del analizador lógico
title-untitled = Captura sin título
notice-view-newer = Los ajustes de vista de este archivo proceden de una versión más reciente y no se aplicaron. Permanecen tal cual en el archivo.

### Ajustes y acerca de

menu-file-settings = Ajustes…
menu-view-scale-up = Interfaz más grande
menu-view-next-tab = Pestaña siguiente
menu-view-previous-tab = Pestaña anterior
menu-view-scale-down = Interfaz más pequeña
menu-view-sample-marks = Mostrar los puntos de muestreo
menu-help-about = Acerca de
settings-title = Ajustes
settings-unsaved-title = Captura sin guardar
settings-remember-choice = Recordar mi elección
settings-language = Idioma
settings-theme = Tema
theme-system = Seguir el sistema
theme-light = Claro
theme-dark = Oscuro
theme-high-contrast = Alto contraste
settings-scale = Escala de la interfaz
settings-memory = Límite de memoria de una captura
settings-memory-unit = MiB
settings-memory-note = Se aplica a la próxima captura.
settings-memory-invalid = Introduzca un número entero de MiB entre { $min } y { $max }.
dialog-close = Cerrar
about-title = Acerca de
about-body = Logic Analyzer { $version }. Registra señales digitales y las muestra en una línea de tiempo; un dispositivo simulado permite probarlo sin hardware.
about-license = Software libre bajo la GNU General Public License, versión 3.

### Decoders: the sample decoder
decoder-sample-clocked-bits-name = Bits con reloj
decoder-sample-clocked-bits-description = Lee bits de una línea de datos en los flancos de una línea de reloj y los agrupa en bytes. Un decodificador de ejemplo que muestra lo que pueden hacer los decodificadores.
decoder-sample-clocked-bits-signal-clock = Reloj
decoder-sample-clocked-bits-signal-data = Datos
decoder-sample-clocked-bits-option-clock_edge = Flanco del reloj
decoder-sample-clocked-bits-choice-clock_edge-rising = Ascendente
decoder-sample-clocked-bits-choice-clock_edge-falling = Descendente
decoder-sample-clocked-bits-option-bit_order = Orden de los bits
decoder-sample-clocked-bits-choice-bit_order-msb = Primero el bit más significativo
decoder-sample-clocked-bits-choice-bit_order-lsb = Primero el bit menos significativo
decoder-sample-clocked-bits-option-bits = Bits por byte
decoder-sample-clocked-bits-option-idle = Límite de inactividad (muestras)
ann-sample-clocked-bits-byte = Byte { $value }
ann-sample-clocked-bits-bit = Bit { $value }
ann-sample-clocked-bits-incomplete = Byte incompleto: { $value } bits
ann-sample-clocked-bits-gap = Aquí se perdieron muestras

### Decoders: I2C
decoder-i2c-name = I2C
decoder-i2c-description = Lee el bus I2C (dos hilos, reloj y datos): la dirección, los bytes y las confirmaciones de cada transacción.
decoder-i2c-signal-scl = Reloj (SCL)
decoder-i2c-signal-sda = Datos (SDA)
decoder-i2c-option-address = Notación de la dirección
decoder-i2c-choice-address-addr7 = Dirección de 7 bits (sin el bit de dirección)
decoder-i2c-choice-address-addr8 = Valor de 8 bits (con el bit de dirección)
decoder-i2c-option-radix = Base numérica
decoder-i2c-choice-radix-hex = Hexadecimal
decoder-i2c-choice-radix-dec = Decimal
decoder-i2c-choice-radix-bin = Binario
ann-i2c-start = Inicio
ann-i2c-repeated-start = Inicio repetido
ann-i2c-stop = Parada
ann-i2c-transaction-write = Escritura en { $value }
ann-i2c-transaction-read = Lectura de { $value }
ann-i2c-transaction-write-long = Escritura en { $value }: { $second }
ann-i2c-transaction-read-long = Lectura de { $value }: { $second }
ann-i2c-address-write = Dirección { $value } (escritura)
ann-i2c-address-read = Dirección { $value } (lectura)
ann-i2c-data = Datos { $value }
ann-i2c-ack = ACK
ann-i2c-nak = NAK
ann-i2c-incomplete = Transacción incompleta
ann-i2c-error-byte-cut = Byte interrumpido tras { $value } bits
ann-i2c-error-address-nak = Dirección { $value } sin confirmar
ann-i2c-error-data-nak = Datos { $value } sin confirmar
ann-i2c-error-empty = Transacción vacía: sin dirección
ann-i2c-error-gap = Aquí se perdieron muestras

decoder-spi-name = SPI
decoder-spi-description = Lee el bus SPI (reloj, habilitación y una o dos líneas de datos): las tramas y las palabras de cada transferencia, con el valor de cada línea de datos.
decoder-spi-signal-mosi = Salida de datos (MOSI, opcional)
decoder-spi-signal-miso = Entrada de datos (MISO, opcional)
decoder-spi-signal-clk = Reloj (SCLK)
decoder-spi-signal-enable = Habilitación (selección de chip, opcional)
decoder-spi-option-order = Orden de los bits
decoder-spi-option-bits = Bits por palabra (1 a 64)
decoder-spi-option-cpol = Polaridad del reloj (CPOL)
decoder-spi-option-cpha = Fase del reloj (CPHA)
decoder-spi-option-enable-active = Línea de habilitación
decoder-spi-choice-order-msb = Bit más significativo primero
decoder-spi-choice-order-lsb = Bit menos significativo primero
decoder-spi-choice-cpol-0 = CPOL = 0: el reloj en reposo está bajo
decoder-spi-choice-cpol-1 = CPOL = 1: el reloj en reposo está alto
decoder-spi-choice-cpha-0 = CPHA = 0: datos leídos en el primer flanco del reloj
decoder-spi-choice-cpha-1 = CPHA = 1: datos leídos en el segundo flanco del reloj
decoder-spi-choice-enable-active-low = Activa en nivel bajo
decoder-spi-choice-enable-active-high = Activa en nivel alto
ann-spi-word-mosi-full = MOSI: { $value }
ann-spi-word-mosi = { $value }
ann-spi-word-mosi-bare = { $second }
ann-spi-word-miso-full = MISO: { $value }
ann-spi-word-miso = { $value }
ann-spi-word-miso-bare = { $second }
ann-spi-word-incomplete = Palabra incompleta: { $second } bits ({ $value })
ann-spi-error-clock-not-idle-low = El reloj no estaba bajo (su nivel de reposo) al empezar la trama
ann-spi-error-clock-not-idle-high = El reloj no estaba alto (su nivel de reposo) al empezar la trama
ann-spi-error-gap = Aquí se perdieron muestras
ann-spi-enable-start = Inicio de trama
ann-spi-enable-end = Fin de trama
ann-spi-clock-sample = Bit leído

decoder-uart-name = UART
decoder-uart-description = Lee una línea serie (un hilo, sin reloj): las tramas de bit de inicio, datos, paridad y bits de parada a la velocidad indicada, con el byte de cada una.
decoder-uart-signal-line = Línea
decoder-uart-option-baud = Velocidad (baudios)
decoder-uart-option-data-bits = Bits de datos (5 a 9)
decoder-uart-option-parity = Paridad
decoder-uart-option-stop-bits = Bits de parada
decoder-uart-option-order = Orden de los bits
decoder-uart-option-invert = Señal invertida
decoder-uart-option-mode = Modo
decoder-uart-choice-parity-none = Ninguna
decoder-uart-choice-parity-even = Par
decoder-uart-choice-parity-odd = Impar
decoder-uart-choice-parity-mark = Marca (siempre 1)
decoder-uart-choice-parity-space = Espacio (siempre 0)
decoder-uart-choice-stop-1 = 1 bit de parada
decoder-uart-choice-stop-1-5 = 1,5 bits de parada
decoder-uart-choice-stop-2 = 2 bits de parada
decoder-uart-choice-order-lsb = Bit menos significativo primero
decoder-uart-choice-order-msb = Bit más significativo primero
decoder-uart-choice-mode-normal = Normal
decoder-uart-choice-mode-address-msb0 = Dirección cuando el bit más significativo es 0
decoder-uart-choice-mode-address-msb1 = Dirección cuando el bit más significativo es 1
ann-uart-char-full = { $value } { $third }
ann-uart-char = { $value }
ann-uart-char-bare = { $second }
ann-uart-byte-full = { $value }
ann-uart-byte = { $value }
ann-uart-byte-bare = { $second }
ann-uart-address-full = Dirección { $value }
ann-uart-address = { $value }
ann-uart-address-bare = { $second }
ann-uart-data-full = Datos { $value }
ann-uart-data = { $value }
ann-uart-data-bare = { $second }
ann-uart-break = Break
ann-uart-incomplete = Trama incompleta
ann-uart-error-parity = Error de paridad
ann-uart-error-framing = Error de trama
ann-uart-error-baud-too-high = La velocidad es demasiado alta para la frecuencia de muestreo de la captura
ann-uart-error-gap = Aquí se perdieron muestras
ann-uart-start = Inicio
ann-uart-bit-read = Bit leído
decoder-modbus-name = Modbus RTU
decoder-modbus-description = Lee los resultados de uno o dos decodificadores UART: la línea del maestro (peticiones) y la del esclavo (respuestas). Divide los bytes en mensajes en los silencios del protocolo, comprueba el CRC, empareja peticiones y respuestas y lee los datos de las funciones comunes.
decoder-modbus-input-tx = Línea del maestro (decodificador TX)
decoder-modbus-input-rx = Línea del esclavo (decodificador RX)
decoder-modbus-option-silence-us = Silencio entre mensajes (µs, 0 = automático)
decoder-modbus-option-check = Verificar el valor de control
decoder-modbus-option-registers = Visualización de registros
decoder-modbus-choice-registers-hex = Hexadecimal
decoder-modbus-choice-registers-dec = Decimal
ann-modbus-req-3-full = { $value }: Leer registros de retención, { $third } desde { $second }
ann-modbus-req-3 = Leer registros de retención
ann-modbus-req-3-bare = { $value } · F03
ann-modbus-rsp-3-full = { $value }: { $second } registros: { $third }
ann-modbus-rsp-3 = Leer registros de retención
ann-modbus-rsp-3-bare = { $value } · F03
ann-modbus-req-1-full = { $value }: Leer bobinas, { $third } desde { $second }
ann-modbus-req-1 = Leer bobinas
ann-modbus-req-1-bare = { $value } · F01
ann-modbus-req-2-full = { $value }: Leer entradas discretas, { $third } desde { $second }
ann-modbus-req-2 = Leer entradas discretas
ann-modbus-req-2-bare = { $value } · F02
ann-modbus-req-4-full = { $value }: Leer registros de entrada, { $third } desde { $second }
ann-modbus-req-4 = Leer registros de entrada
ann-modbus-req-4-bare = { $value } · F04
ann-modbus-req-5-full = { $value }: Escribir una bobina { $second } = { $third }
ann-modbus-req-5 = Escribir una bobina
ann-modbus-req-5-bare = { $value } · F05
ann-modbus-req-6-full = { $value }: Escribir un registro { $second } = { $third }
ann-modbus-req-6 = Escribir un registro
ann-modbus-req-6-bare = { $value } · F06
ann-modbus-req-15-full = { $value }: Escribir varias bobinas, { $third } desde { $second }
ann-modbus-req-15 = Escribir varias bobinas
ann-modbus-req-15-bare = { $value } · F15
ann-modbus-req-16-full = { $value }: Escribir varios registros, { $third } desde { $second }
ann-modbus-req-16 = Escribir varios registros
ann-modbus-req-16-bare = { $value } · F16
ann-modbus-req-22-full = { $value }: Escribir un registro con máscara { $second }, máscaras { $third }
ann-modbus-req-22 = Escribir un registro con máscara
ann-modbus-req-22-bare = { $value } · F22
ann-modbus-req-23-full = { $value }: Leer/escribir varios registros: lectura { $second }, escritura { $third }
ann-modbus-req-23 = Leer/escribir varios registros
ann-modbus-req-23-bare = { $value } · F23
ann-modbus-req-43-full = { $value }: Leer la identificación del dispositivo, categoría { $second }, desde el objeto { $third }
ann-modbus-req-43 = Leer la identificación del dispositivo
ann-modbus-req-43-bare = { $value } · F43
ann-modbus-rsp-1-full = { $value }: { $second } bytes (bobinas): { $third }
ann-modbus-rsp-1 = Leer bobinas
ann-modbus-rsp-1-bare = { $value } · F01
ann-modbus-rsp-2-full = { $value }: { $second } bytes (entradas): { $third }
ann-modbus-rsp-2 = Leer entradas discretas
ann-modbus-rsp-2-bare = { $value } · F02
ann-modbus-rsp-4-full = { $value }: { $second } registros: { $third }
ann-modbus-rsp-4 = Leer registros de entrada
ann-modbus-rsp-4-bare = { $value } · F04
ann-modbus-rsp-5-full = { $value }: Escribir una bobina { $second }: { $third }
ann-modbus-rsp-5 = Escribir una bobina
ann-modbus-rsp-5-bare = { $value } · F05
ann-modbus-rsp-6-full = { $value }: Escribir un registro { $second }: { $third }
ann-modbus-rsp-6 = Escribir un registro
ann-modbus-rsp-6-bare = { $value } · F06
ann-modbus-rsp-15-full = { $value }: Escribir varias bobinas desde { $second }: { $third }
ann-modbus-rsp-15 = Escribir varias bobinas
ann-modbus-rsp-15-bare = { $value } · F15
ann-modbus-rsp-16-full = { $value }: Escribir varios registros desde { $second }: { $third }
ann-modbus-rsp-16 = Escribir varios registros
ann-modbus-rsp-16-bare = { $value } · F16
ann-modbus-rsp-22-full = { $value }: Escribir un registro con máscara { $second }: { $third }
ann-modbus-rsp-22 = Escribir un registro con máscara
ann-modbus-rsp-22-bare = { $value } · F22
ann-modbus-rsp-23-full = { $value }: { $second } registros: { $third }
ann-modbus-rsp-23 = Leer/escribir varios registros
ann-modbus-rsp-23-bare = { $value } · F23
ann-modbus-rsp-43-full = { $value }: Leer la identificación del dispositivo: { $second } objetos, nivel de conformidad { $third }
ann-modbus-rsp-43 = Leer la identificación del dispositivo
ann-modbus-rsp-43-bare = { $value } · F43
ann-modbus-fn-other-full = { $value }: Función { $second }, { $third } bytes
ann-modbus-fn-other = Función { $second }
ann-modbus-fn-other-bare = { $value } · { $second }
ann-modbus-exception-1-full = { $value }: Función { $second } falló: Función ilegal
ann-modbus-exception-1 = Función ilegal
ann-modbus-exception-1-bare = { $value } · { $third }
ann-modbus-exception-2-full = { $value }: Función { $second } falló: Dirección de datos ilegal
ann-modbus-exception-2 = Dirección de datos ilegal
ann-modbus-exception-2-bare = { $value } · { $third }
ann-modbus-exception-3-full = { $value }: Función { $second } falló: Valor de datos ilegal
ann-modbus-exception-3 = Valor de datos ilegal
ann-modbus-exception-3-bare = { $value } · { $third }
ann-modbus-exception-4-full = { $value }: Función { $second } falló: Fallo del dispositivo
ann-modbus-exception-4 = Fallo del dispositivo
ann-modbus-exception-4-bare = { $value } · { $third }
ann-modbus-exception-5-full = { $value }: Función { $second } falló: Confirmación
ann-modbus-exception-5 = Confirmación
ann-modbus-exception-5-bare = { $value } · { $third }
ann-modbus-exception-6-full = { $value }: Función { $second } falló: Dispositivo ocupado
ann-modbus-exception-6 = Dispositivo ocupado
ann-modbus-exception-6-bare = { $value } · { $third }
ann-modbus-exception-8-full = { $value }: Función { $second } falló: Error de paridad de memoria
ann-modbus-exception-8 = Error de paridad de memoria
ann-modbus-exception-8-bare = { $value } · { $third }
ann-modbus-exception-10-full = { $value }: Función { $second } falló: Ruta de pasarela no disponible
ann-modbus-exception-10 = Ruta de pasarela no disponible
ann-modbus-exception-10-bare = { $value } · { $third }
ann-modbus-exception-11-full = { $value }: Función { $second } falló: El destino de la pasarela no responde
ann-modbus-exception-11 = El destino de la pasarela no responde
ann-modbus-exception-11-bare = { $value } · { $third }
ann-modbus-exception-other-full = { $value }: Función { $second } falló: Excepción { $third }
ann-modbus-exception-other = Excepción { $third }
ann-modbus-exception-other-bare = { $value } · { $third }
ann-modbus-short-full = { $value } bytes: demasiado corto
ann-modbus-short = Demasiado corto
ann-modbus-short-bare = { $value }
ann-modbus-long = Más de 256 bytes
ann-modbus-incomplete = Mensaje incompleto
ann-modbus-error-crc = Valor de control { $value }, esperado { $second }
ann-modbus-error-line = Byte dañado en la línea
ann-modbus-error-mismatch = La respuesta no corresponde a la petición
ann-modbus-error-no-answer = Sin respuesta
ann-modbus-error-not-bytes = La trama no tiene 8 bits
ann-modbus-error-bad-layout = Los datos no corresponden a la función

### Decoders: menu, panel and the selected annotation
menu-decoders = Decodificadores
menu-decoders-add = Añadir decodificador
menu-decoders-previous = Anotación anterior
menu-decoders-next = Anotación siguiente
menu-decoders-goto = Ir a la anotación seleccionada
panel-decoders = Decodificadores
decoders-add = Añadir decodificador
decoders-empty = Aún no hay decodificadores. Añada uno para ver qué dicen las señales.
decoders-need-capture = Primero capture o abra señales.
decoder-state-waiting = En espera
decoder-state-running = En ejecución
decoder-state-finished = Terminado
decoder-state-cancelled = Cancelado
decoder-state-failed = Falló
decoder-needs-channels = Elija los canales para iniciar la decodificación.
decoder-needs-inputs = Elija los decodificadores de los que leer para iniciar la decodificación.
decoder-input-none = — ninguno —
decoder-channel-none = (ninguno)
decoder-channel-unavailable = { $name } (no grabado)
decoder-channel-group-constants = Constantes
decoder-channel-group-physical = Canales
decoder-channel-group-instance = { $name } · { $prefix }
channel-picker-unassigned = sin asignar
channel-picker-filter = Escriba para filtrar
channel-picker-pick = Elegir una pista en la vista de señales (Escape cancela)
decoder-bus-remove-line = Quitar la última línea
decoder-bus-fill-following = Rellenar con los canales siguientes
decoder-bus-fill-names = Rellenar por nombres
channel-picker-no-match = Ningún canal coincide
channel-picker-used-by = usado por { $name }
channel-picker-recognised = encontrado por su nombre
decoder-channels-unrecorded = Un canal de este decodificador no se graba, así que el decodificador no se ejecuta.
decoder-annotations = Anotaciones: { $number }
decoder-incomplete = Resultados incompletos

### Decoders: the simulation of signals that are valid for a decoder
decoder-generator-errors = Introducir errores a propósito en las señales simuladas
decoder-generator-rate = Aproximadamente uno de cada tantos bytes se corta

### Decoders: running, cancelling and the memory limit
decoder-cancel = Cancelar
# The button in the header of a decoder that opens the list of the channels it publishes.
settings-decoder-memory = Límite de memoria de los resultados de los decodificadores
settings-decoder-memory-note = Compartido por todos los decodificadores. Se aplica a la próxima pasada.

### Decoders: stacking
decoder-source = Lee de
decoder-source-capture = La captura
dialog-remove-decoder-title = Quitar decodificador
dialog-remove-decoder-body = Otros decodificadores leen de este. Si lo quita, también se quitan ellos. La captura no se ve afectada.
dialog-remove-decoder-confirm = Quitar todos

### Decoders: saving and opening
notice-decoders-newer = Este archivo tiene decodificadores de una versión más reciente de la aplicación. Se conservan tal cual y no se muestran; la captura se abre con normalidad.
notice-layout-newer = Este archivo contiene alturas de señales guardadas por una versión más reciente de la aplicación. Se conservan tal cual y no se muestran; la captura se abre con alturas automáticas.
notice-virtual-lanes-newer = Los canales virtuales mostrados en este archivo proceden de una versión más reciente y no se muestran. Se conservan tal cual en el archivo.
notice-virtual-lanes-dropped = Canales virtuales mostrados cuyo decodificador o canal no está en este archivo: { $text }. No se muestran.
notice-buses-newer = Los buses de este archivo proceden de una versión más reciente y no se muestran. Se conservan tal cual en el archivo.
notice-buses-changed = Buses que no se pudieron restaurar tal como se guardaron: { $text }. Se quitaron sus líneas que faltan, y se desagrupó el bus cuyos nombres de canal ya no lo forman o al que le quedan menos de dos líneas.
notice-buses-decoder-removed = El decodificador eliminado quitó sus canales de estos buses: { $text }. Se desagrupó el bus que quedó con menos de dos líneas.
notice-source-removed = Se quitó { $text }: los decodificadores que leían sus canales tienen ahora esos roles vacíos. Elija otros canales para ellos.
notice-outputs-removed = Una fórmula que leían otros decodificadores ya no existe, así que perdieron ese canal: { $text }. Elija otros canales para ellos.
notice-channel-names-cleared = Algunos nombres de canal de este archivo ya no se permiten (un nombre repetido o con un punto), así que estos canales muestran su etiqueta predeterminada: { $text }. Cámbieles el nombre si lo desea.
notice-results-outdated = Los resultados guardados de estos decodificadores proceden de una versión anterior, así que se vuelven a decodificar: { $text }.
settings-save-decoder-results = Guardar los resultados decodificados con la sesión
settings-save-decoder-results-note = El archivo es más grande. Sin esto, los decodificadores se ejecutan de nuevo al abrir el archivo.

### Tabs
tabs-capture = Captura
tabs-unsaved-capture = { $rate }, { $length }
tabs-untitled = Sin título { $number }
tabs-keep = Conservar esta captura en su propia pestaña
tabs-close = Cerrar
tabs-clear = Vaciar
tabs-copy = Copiar a
tabs-copy-decoders = Decodificadores
tabs-copy-channels = Ajustes de los canales
tabs-copy-all = Todos los ajustes
tabs-locked = No se puede cambiar de pestaña mientras hay una captura o una operación de archivo en curso
notice-tab-restore-failed = No se pudo restaurar una pestaña de la sesión anterior y se muestra vacía: { $text }
dialog-close-tab-title = ¿Cerrar la pestaña?
dialog-close-tab-body = La pestaña «{ $text }» no se ha guardado. ¿Qué quiere hacer con ella?
dialog-close-failed-title = No se pudieron conservar las pestañas
dialog-close-failed-body = Estas pestañas no se pudieron conservar para el próximo inicio: { $text }. Guárdelas en archivos, cierre de todos modos y piérdalas, o vuelva atrás.
dialog-close-anyway = Cerrar de todos modos
dialog-overwrite-open-title = ¿Reemplazar el archivo abierto?
dialog-overwrite-open-body = El archivo «{ $text }» está abierto en otra pestaña. Guardar aquí lo reemplaza; esa pestaña sigue mostrando sus propios datos.
dialog-overwrite-open-confirm = Reemplazar

notice-unknown-option = Estas opciones de la línea de órdenes no se conocen y se han ignorado: { $text }. Los archivos indicados en la línea de órdenes se abren igualmente.
status-files-waiting = { $count ->
    [one] 1 archivo en espera
   *[other] { FORMAT_NUMBER($count) } archivos en espera
}
instance-unreachable-title = Logic Analyzer ya se está ejecutando
instance-unreachable-body = Logic Analyzer ya se está ejecutando pero no responde, así que el archivo no se pudo abrir en él. Cambie a su ventana, o ciérrelo (o finalícelo en el administrador de tareas) y vuelva a intentarlo.
decoder-pcf8574-name = Expansor de puertos I2C
decoder-pcf8574-description = Lee los resultados de un decodificador I2C y sigue los ocho pines P0 a P7 de un PCF8574 o PCF8574A: cada byte escrito en el chip los fija y cada byte leído los muestra. Los pines son canales virtuales que otros decodificadores pueden leer.
decoder-pcf8574-chip = Chip
decoder-pcf8574-chip-pcf8574 = PCF8574 (0x20–0x27)
decoder-pcf8574-chip-pcf8574a = PCF8574A (0x38–0x3F)
decoder-pcf8574-address = Pines de dirección A2 A1 A0
decoder-parallel-name = Bus paralelo
decoder-parallel-description = Lee un bus paralelo (líneas de datos y de dirección, strobes de lectura y escritura, selección de chip y líneas de control): un ciclo en cada flanco de muestreo de un strobe, con su sentido, su dirección y sus datos. Un preajuste fija los niveles y flancos de un bus conocido y encuentra sus líneas por su nombre.
decoder-logic-name = Expresiones lógicas
decoder-logic-description = Calcula canales a partir de canales con fórmulas en un subconjunto de VHDL (and, or, xor, not, rebanadas, comparaciones, when … else). Cada salida es un canal que se puede mostrar como pista y leer con otros decodificadores; las entradas se encuentran por su nombre.
decoder-logic-option-formulas = Fórmulas
logic-apply = Aplicar
logic-inputs = Entradas
logic-not-applied = Cambios no aplicados
logic-input-name = Nombre de la nueva entrada
logic-input-add = Añadir entrada
logic-input-name-invalid = No es un nombre que las fórmulas puedan usar: una letra latina, luego letras, dígitos y guiones bajos sueltos, como máximo 16 caracteres, y no una palabra reservada.
logic-input-name-taken = Otra entrada o una salida tiene este nombre.
logic-input-rename = Renombrar a…
logic-input-remove = Quitar la entrada
logic-input-to-choose = Por elegir: no se calcula nada hasta que cada línea tenga un canal.
logic-error-syntax = Se esperaba { $expected ->
    [value] un valor
    [name] un nombre
    [number] un número
    [bit] '0' o '1'
    [assign] «<=»
    [semicolon] «;»
    [close] «)»
    [else] «else»
    [downto] «downto»
    [quote] «"»
   *[formula] una fórmula
}, se encontró { $at ->
    [end] el final del texto
    [line-end] el final de la línea
   *[token] «{ $found }»
}.
logic-error-mixed = «{ $first }» y «{ $second }» necesitan paréntesis que muestren cuál va primero.
logic-error-chain = «{ $operator }» no se puede encadenar: añada paréntesis.
logic-error-reserved = «{ $name }» es una palabra reservada y no puede ser un nombre.
logic-error-name = «{ $name }» no es un nombre válido: una letra latina, luego letras, dígitos y guiones bajos sueltos, 16 caracteres como máximo.
logic-error-bits = { $text } no es una cadena de bits válida: de 1 a 32 bits de 0 y 1, o dígitos hexadecimales tras x.
logic-error-downto = Escriba los índices de mayor a menor con «downto».
logic-error-index = { $name }({ $index }) sale de la entrada, que tiene { $width } líneas.
logic-error-width = Los lados tienen { $left } y { $right } bits: compare valores del mismo ancho.
logic-error-not-bit = «{ $name }» tiene varias líneas: tome una con un índice o compárela con una cadena de bits.
logic-error-twice = «{ $name }» se asigna dos veces.
logic-error-order = «{ $name }» se usa antes de su fórmula: mueva esa fórmula más arriba.
logic-error-input-output = «{ $name }» es el nombre de una entrada y no puede ser una salida.
logic-error-too-many = Límite de { $limit } superado: como máximo 32 salidas, 32 líneas en una entrada y 96 líneas de entrada en total.
logic-error-too-deep = Anidado a más de { $limit } niveles: divida la fórmula.
logic-error-too-long = El texto supera los { $limit } bytes.
logic-error-more = Otros problemas no mostrados: { $count }.
decoder-parallel-bus-d = Datos (D)
decoder-parallel-bus-a = Dirección (A, opcional)
decoder-parallel-signal-rd = Strobe de lectura (RD, opcional)
decoder-parallel-signal-wr = Strobe de escritura (WR, opcional)
decoder-parallel-signal-iord = Strobe de lectura E/S (IORD, opcional)
decoder-parallel-signal-iowr = Strobe de escritura E/S (IOWR, opcional)
decoder-parallel-signal-e = Strobe de habilitación (E, opcional)
decoder-parallel-signal-psen = Habilitación de memoria de programa (PSEN, opcional)
decoder-parallel-signal-ale = Retención de dirección (ALE, opcional)
decoder-parallel-signal-rw = Lectura/escritura (R/W, opcional)
decoder-parallel-signal-cs = Selección de chip (CS, opcional)
decoder-parallel-signal-io-m = E/S o memoria (IO/M, opcional)
decoder-parallel-signal-rs = Selección de registro (RS, opcional)
decoder-parallel-signal-ready = Listo (READY, opcional)
decoder-parallel-option-preset = Preajuste
decoder-parallel-preset-none = Ninguno
decoder-parallel-preset-memory = Memoria (RD, WR, CS activos en bajo)
decoder-parallel-preset-i8080 = Intel 8080 (IO/M)
decoder-parallel-preset-m6800 = Motorola 6800 (E, R/W)
decoder-parallel-preset-i8051 = Intel 8051 (ALE, PSEN, AD)
decoder-parallel-preset-multibus = Multibus (XACK)
decoder-parallel-preset-hd44780 = Pantalla HD44780, conectada directamente
decoder-parallel-preset-hd44780-backpack = Pantalla HD44780 a través de un módulo PCF8574
decoder-parallel-option-rd-level = Nivel activo de RD
decoder-parallel-option-wr-level = Nivel activo de WR
decoder-parallel-option-iord-level = Nivel activo de IORD
decoder-parallel-option-iowr-level = Nivel activo de IOWR
decoder-parallel-option-psen-level = Nivel activo de PSEN
decoder-parallel-option-e-level = Nivel activo de E
decoder-parallel-option-ale-level = Nivel activo de ALE
decoder-parallel-option-cs-level = Nivel activo de CS
decoder-parallel-option-rd-edge = Flanco de muestreo de RD
decoder-parallel-option-wr-edge = Flanco de muestreo de WR
decoder-parallel-option-iord-edge = Flanco de muestreo de IORD
decoder-parallel-option-iowr-edge = Flanco de muestreo de IOWR
decoder-parallel-option-psen-edge = Flanco de muestreo de PSEN
decoder-parallel-option-e-edge = Flanco de muestreo de E
decoder-parallel-option-rw-read = Nivel de R/W en una lectura
decoder-parallel-option-io-m-io = Nivel de IO/M para E/S
decoder-parallel-option-settle = Tiempo de estabilización sin strobes (muestras)
decoder-parallel-choice-low = Bajo
decoder-parallel-choice-high = Alto
decoder-parallel-choice-end = Final del pulso
decoder-parallel-choice-start = Inicio del pulso
ann-parallel-write-max = E { $value }
ann-parallel-write-full = E { $second }
ann-parallel-write = E { $third }
ann-parallel-write-bare = E
ann-parallel-read-max = L { $value }
ann-parallel-read-full = L { $second }
ann-parallel-read = L { $third }
ann-parallel-read-bare = L
ann-parallel-cycle-max = { $value }
ann-parallel-cycle-full = { $second }
ann-parallel-cycle = { $third }
ann-parallel-cycle-bare = ?
ann-parallel-unstable = inestable: { $value }
ann-parallel-overlap = strobes de lectura y escritura a la vez
ann-pcf8574-write-full = 0x{ $value } · { $second }
ann-pcf8574-write = 0x{ $value }
ann-pcf8574-write-bare = { $value }
ann-pcf8574-read-long = leído 0x{ $value } · { $second }
ann-pcf8574-read = L { $value }
ann-pcf8574-nak-long = sin acuse de recibo
ann-pcf8574-nak = NAK
# El menú contextual de una pista y la cabecera de un bus (especificación 028).
lane-menu-make-bus = Crear un bus
lane-menu-show-value = Mostrar como valor
lane-menu-show-lines = Mostrar como líneas
lane-menu-fold = Contraer
lane-menu-unfold = Expandir
lane-menu-rename-bus = Cambiar nombre
lane-menu-ungroup = Desagrupar
bus-missing = { $count ->
    [one] línea que falta: { $text }
   *[other] líneas que faltan: { $text }
}
# Los rechazos de la regla de nombres de los buses, con el canal (especificación 028).
refused-bus-repeat = El canal { $text } tiene el mismo número que otra línea del bus. Elija líneas con números distintos. No se ha cambiado nada.
refused-bus-other-prefix = El nombre del canal { $text } no empieza como los de las demás líneas. Elija líneas cuyos nombres compartan un prefijo, como D0 a D7. No se ha cambiado nada.
refused-bus-no-number = El nombre del canal { $text } no termina en un número. Elija líneas con un número en el nombre, como D0 a D7, o cambie el nombre del canal. No se ha cambiado nada.
refused-bus-in-bus = El canal { $text } ya es una línea de un bus. Elija otras líneas o desagrupe primero ese bus. No se ha cambiado nada.
refused-bus-too-wide = Las líneas hasta el canal { $text } abarcan más de 32 números. Elija líneas que abarquen como máximo 32 números. No se ha cambiado nada.
refused-bus-too-few = Un bus necesita al menos dos líneas, y junto al canal { $text } no hay ninguna línea con el mismo prefijo. Seleccione las líneas que quiere agrupar o cambie el nombre de los canales. No se ha cambiado nada.
channel-picker-group-buses = Buses
channel-picker-bus-lines = { $count ->
    [one] { FORMAT_NUMBER($count) } línea
   *[other] { FORMAT_NUMBER($count) } líneas
}
notice-bus-lines-left-out = El bus tiene más líneas de las que lee el decodificador; se omitieron estas: { $text }.
