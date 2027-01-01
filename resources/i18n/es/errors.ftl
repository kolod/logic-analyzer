### status: draft
### Borrador traducido automáticamente; debe revisarlo una persona con el español como lengua materna.
### Las claves coinciden con los textos en inglés (`en/errors.ftl`).

error-unexpected = Ocurrió un problema inesperado (código { $code }). Inténtelo de nuevo; si sigue ocurriendo, infórmelo adjuntando el archivo de registro.

### Dispositivos

error-device-busy = Este dispositivo ya está en uso por otra captura. Detenga esa captura o elija otro dispositivo.
error-device-disconnected = El dispositivo se desconectó. Todo lo capturado hasta ahora se conserva. Vuelva a conectar el dispositivo e inicie una nueva captura.
error-device-driver_error = El dispositivo notificó un error y la captura se detuvo. Todo lo capturado hasta ahora se conserva. Desconecte y vuelva a conectar el dispositivo, y pruebe de nuevo.
error-device-driver_panic = El controlador de este dispositivo se detuvo de forma inesperada. Todo lo capturado hasta ahora se conserva. Vuelva a conectar el dispositivo y pruebe de nuevo; si sigue ocurriendo, infórmelo adjuntando el archivo de registro.
error-device-invalid_capabilities = El dispositivo se describió de una forma que el programa no puede usar, por lo que no está disponible. Vuelva a conectarlo y, si el problema continúa, infórmelo adjuntando el archivo de registro.
error-device-invalid_capture_length = La duración de captura solicitada no es posible con este dispositivo. Elija una duración más corta u otro dispositivo.
error-device-invalid_channel = Los canales elegidos no existen en este dispositivo. Elija canales que el dispositivo tenga.
error-device-invalid_state = Esa acción no es posible en este momento. Espere a que termine la operación en curso y pruebe de nuevo.
error-device-memory_budget = Es posible que una captura de esta duración no quepa en la memoria. Elija una captura más corta o permita que el programa use más memoria.
error-device-not_found = El dispositivo no está conectado o ya no está disponible. Compruebe la conexión y actualice la lista de dispositivos.
error-device-transport = Falló la comunicación con el dispositivo. Todo lo capturado hasta ahora se conserva. Compruebe el cable y el puerto USB y pruebe de nuevo.
error-device-trigger_timeout = La condición del disparador no se produjo a tiempo, por lo que la captura no comenzó. Compruebe la configuración del disparador y la señal, o capture sin disparador.
error-device-unresponsive = El dispositivo dejó de responder. Todo lo capturado hasta ahora se conserva. Desconéctelo, vuelva a conectarlo y pruebe de nuevo.
error-device-unsupported_sample_rate = Este dispositivo no puede capturar con la frecuencia de muestreo elegida. Elija una de las frecuencias que ofrece el dispositivo.
error-device-unsupported_trigger = Este dispositivo no admite el disparador elegido. Elija un disparador que ofrezca el dispositivo o capture sin disparador.
error-device-unsupported_bursts = Este dispositivo no admite tantas capturas seguidas (ráfagas). Reduzca el número de ráfagas o capture una sola vez.

### Archivos de sesión

error-session-cancelled = Se canceló la operación. No se cambió nada.
error-session-damaged = El archivo de sesión está dañado y no se puede abrir. Si tiene una copia de seguridad del archivo, ábrala en su lugar.
error-session-inconsistent = El archivo de sesión contiene datos contradictorios y no se puede abrir. Si tiene una copia de seguridad del archivo, ábrala en su lugar.
error-session-internal = El programa encontró un problema inesperado al procesar el archivo de sesión. Inténtelo de nuevo; si sigue ocurriendo, infórmelo adjuntando el archivo de registro.
error-session-decoders_dropped = Los decodificadores de este archivo se configuraron con una versión anterior del programa y no se pueden leer, así que el archivo se abrió sin ellos. La captura, la vista y los marcadores se conservan. Vuelva a añadir los decodificadores si los necesita.
error-session-invalid_input = No se puede usar el nombre o la ubicación del archivo. Elija otro nombre de archivo u otra carpeta.
error-session-io_read = No se pudo leer el archivo de sesión. Compruebe que el archivo existe y que tiene permiso para abrirlo, y pruebe de nuevo.
error-session-io_write = No se pudo guardar el archivo de sesión. Su archivo existente no se modificó. Compruebe que hay espacio libre en el disco y que puede escribir en la carpeta, o elija otra ubicación.
error-session-memory_budget = Esta sesión es demasiado grande para abrirla con el límite de memoria actual. Permita que el programa use más memoria o abra un archivo más pequeño.
error-session-not_a_session = Este archivo no es un archivo de sesión de este programa. Elija un archivo guardado por él.
error-session-too_large = Este archivo de sesión es más grande de lo que permite el programa. Abra un archivo más pequeño.
error-session-truncated = El archivo de sesión está incompleto, probablemente porque se cortó al copiarlo o guardarlo. Si tiene una copia de seguridad, ábrala en su lugar.
error-session-unknown_critical_section = Este archivo de sesión necesita una versión más reciente del programa. Actualice el programa para abrirlo.
error-session-unsupported_version = Este archivo de sesión fue creado por una versión más reciente del programa. Actualice el programa para abrirlo.
error-session-worker_failed = El guardado o la apertura de la sesión se detuvo de forma inesperada. Sus datos en el programa no se modificaron. Inténtelo de nuevo; si sigue ocurriendo, infórmelo adjuntando el archivo de registro.

### Almacenamiento de las señales capturadas

error-storage-channel_out_of_range = Ese canal no existe en esta captura. Elija un canal que la captura tenga.
error-storage-chunk_empty = El dispositivo entregó un bloque de datos vacío. Pruebe de nuevo; si sigue ocurriendo, infórmelo adjuntando el archivo de registro.
error-storage-chunk_out_of_order = Los datos llegaron en desorden, por lo que la captura se detuvo. Todo lo capturado hasta ahora se conserva. Pruebe de nuevo; si sigue ocurriendo, infórmelo adjuntando el archivo de registro.
error-storage-derived_out_of_order = El decodificador produjo la señal de un canal virtual en desorden, por lo que esa parte no se conservó. La captura no se modifica. Infórmelo adjuntando el archivo de registro.
error-storage-chunk_too_large = El dispositivo entregó de una vez más datos de los que el programa acepta. Pruebe de nuevo con una frecuencia de muestreo menor.
error-storage-closed = La captura ya terminó y no admite más datos. Inicie una nueva captura.
error-storage-internal = El programa encontró un problema inesperado al almacenar la captura. Todo lo capturado hasta ahora se conserva. Infórmelo adjuntando el archivo de registro.
error-storage-invalid_channel_count = No se admite esa cantidad de canales. Elija entre 1 y 32 canales.
error-storage-invalid_gap = Se describió incorrectamente un hueco de la captura. Todo lo capturado hasta ahora se conserva. Infórmelo adjuntando el archivo de registro.
error-storage-invalid_limits = Los límites de memoria o de tamaño no son válidos. Abra la configuración e introduzca valores válidos.
error-storage-invalid_pixels = No se pudo dibujar la vista con ese ancho. Cambie el tamaño de la ventana o el zoom y pruebe de nuevo.
error-storage-cancelled = Se canceló la operación. No se cambió nada.
error-storage-invalid_restore = La captura guardada no cumple las reglas de las capturas y no se puede abrir. Si tiene una copia de seguridad del archivo, ábrala en su lugar.
error-storage-invalid_sample_rate = La frecuencia de muestreo debe ser mayor que cero. Introduzca una frecuencia de muestreo válida.
error-storage-invalid_window = La parte de la captura que se debe mostrar no es válida. Seleccione un rango que empiece antes de terminar.
error-storage-memory_limit = La captura alcanzó el límite de memoria y se detuvo. Todo lo capturado hasta ahora se conserva. Guárdela y luego aumente el límite de memoria o capture menos datos.
error-storage-position_overflow = La captura se hizo más larga de lo que el programa puede manejar y se detuvo. Todo lo capturado hasta ahora se conserva. Guárdela y capture en partes más cortas.

### Aplicación y configuración

error-host-settings_unreadable = No se pudo leer el archivo de configuración, por lo que se usa la configuración predeterminada. Compruebe que tiene permiso para leer el archivo; sus opciones se guardarán de nuevo cuando las cambie.
error-host-settings_invalid = El archivo de configuración está dañado o es de otra versión, por lo que se usa la configuración predeterminada. Vuelva a elegir sus opciones; se guardarán cuando las cambie.
error-host-settings_write = No se pudo guardar su configuración y se perderá al cerrar el programa. Compruebe que la carpeta de configuración existe y que puede escribir en ella.
error-host-view_invalid = No se pudo restaurar la vista guardada de esta sesión (nombres de canales, colores y marcadores), por lo que se muestran los valores predeterminados. Las señales capturadas no se ven afectadas. Vuelva a elegir los nombres y los colores si los necesita.
error-host-layout_invalid = No se pudieron restaurar las alturas guardadas de las señales de esta sesión, así que se muestran las alturas automáticas. Las señales capturadas no se ven afectadas. Elija de nuevo las alturas si lo desea.
error-host-virtual_lanes_invalid = No se pudieron restaurar los canales virtuales mostrados como señales en esta sesión, así que no se muestran. Las señales capturadas y los decodificadores no se ven afectados. Muéstrelos de nuevo desde el menú del decodificador si lo desea.
error-host-buses_invalid = No se pudieron restaurar los buses de esta sesión, así que los canales se muestran uno a uno. Las señales capturadas y los decodificadores no se ven afectados. Vuelva a crear los buses si los necesita.
error-host-render_failed = No se pudieron dibujar las señales. La captura no se ve afectada y aún puede guardarse. Cambie el zoom o el tamaño de la ventana; si sigue ocurriendo, infórmelo adjuntando el archivo de registro.
error-host-internal = Ocurrió un problema inesperado al ejecutar su orden, que no se ejecutó. Su captura no se ve afectada. Inténtelo de nuevo; si sigue ocurriendo, infórmelo adjuntando el archivo de registro.
error-host-invalid_command = Esa acción no es posible en este momento. Espere a que termine la operación en curso y pruebe de nuevo.

# Decoders: faults, refused choices and the saved decoder setup.
error-decoder-failed = Un decodificador se detuvo con un error. Las anotaciones producidas antes se conservan y se marcan como incompletas. Cambie su configuración o ejecútelo de nuevo; la captura no se ve afectada.
error-decoder-panicked = Un decodificador falló de forma inesperada. Las anotaciones producidas antes se conservan y se marcan como incompletas. Ejecútelo de nuevo; si sigue ocurriendo, infórmelo adjuntando el archivo de registro. La captura no se ve afectada.
error-decoder-not_responding = Un decodificador dejó de responder y se abandonó. Lo que produjo antes se conserva y se marca como incompleto. Ejecútelo de nuevo o quítelo; la captura no se ve afectada.
error-decoder-memory_limit = Los resultados de los decodificadores alcanzaron el límite de memoria, por lo que la decodificación se detuvo. Todo lo encontrado hasta ahora se conserva y se marca como incompleto. Quite otros decodificadores o aumente el límite en la configuración.
error-decoder-annotation_limit = Un decodificador alcanzó el límite de anotaciones y se detuvo. Todo lo encontrado hasta ahora se conserva y se marca como incompleto. Decodifique una parte más corta de la captura o elija ajustes más estrictos.
error-decoder-invalid_output = Un decodificador produjo algunos resultados no válidos. Se omitieron; se muestran los resultados válidos. Si sigue ocurriendo, infórmelo adjuntando el archivo de registro.
error-decoder-invalid_setup = Esa opción de configuración no es válida para este decodificador, por lo que no se cambió nada. Elija otro canal o valor.
error-decoder-stack_cycle = Esa elección haría que los decodificadores dependieran unos de otros en círculo, por lo que no se cambió nada. Elija otra fuente.
error-decoder-stack_incompatible = Ese decodificador no puede leer los resultados del decodificador elegido, por lo que no se cambió nada. Elija otra fuente.
error-decoder-stack_too_deep = Esa cadena de decodificadores sería demasiado larga, por lo que no se cambió nada. Use una cadena más corta.
error-decoder-too_many_instances = Se alcanzó el límite de decodificadores por captura, por lo que no se añadió ninguno. Quite uno primero.
error-decoder-too_many_stuck = Varios decodificadores dejaron de responder y siguen bloqueados, por lo que no se inicia una nueva decodificación. Reinicie la aplicación para liberarlos; la captura no se ve afectada.
error-decoder-section_invalid = La parte de decodificadores de este archivo de sesión está dañada. Se restauraron los decodificadores que se pudieron leer; la captura y el resto de la sesión no se ven afectados.
error-decoder-unknown_decoder = Esta sesión usa un decodificador que esta versión de la aplicación no tiene. Se omitió y se restauró el resto de la sesión.
error-decoder-options_skipped = Algunas opciones guardadas de un decodificador no se entendieron y se omitieron, por lo que se usan los valores predeterminados. Revise la configuración del decodificador.
error-decoder-virtual_channel_unknown = Ese canal virtual no existe: su decodificador se quitó o ya no lo publica, por lo que no se cambió nada. Elija otro canal.
error-decoder-bus_size = Las líneas de ese bus deben elegirse en orden, desde la primera, hasta el número que permite el decodificador, por lo que no se cambió nada. Elija la línea siguiente o quite la última.
error-decoder-source_incomplete = El decodificador cuyos canales lee este se detuvo antes de tiempo, por lo que los resultados terminan donde terminan sus canales. Revise ese decodificador y vuelva a iniciarlo para decodificar el resto.
error-decoder-source_removed = Se quitó el decodificador cuyos canales leía este, así que esos roles quedaron vacíos y se borraron los resultados. Elija otros canales para volver a decodificar.

### WeAct LogicAnalyzer

error-weact-access_denied = Este programa no tiene permiso para abrir el WeAct LogicAnalyzer. Compruebe que la regla de acceso (udev) de la documentación está instalada y luego desconecte y vuelva a conectar el dispositivo.
error-weact-driver_missing = El WeAct LogicAnalyzer no usa el controlador WinUSB, por lo que no se puede abrir. Consulte la documentación para instalar WinUSB con Zadig y vuelva a conectar el dispositivo.
error-weact-in_use = El WeAct LogicAnalyzer está siendo usado por otro programa. Cierre el otro programa (por ejemplo PulseView) e inténtelo de nuevo.
error-weact-firmware_rejected = El WeAct LogicAnalyzer no aceptó el firmware o indica una versión que este programa no conoce. Desconecte el dispositivo, vuelva a conectarlo e inténtelo de nuevo.
error-weact-not_renumerated = El WeAct LogicAnalyzer no volvió tras cargar su firmware. Desconéctelo, espere unos segundos y vuelva a conectarlo.
error-weact-preparing = El WeAct LogicAnalyzer todavía se está preparando. Espere un momento y vuelva a iniciar.
error-weact-no_data = El WeAct LogicAnalyzer no envió ningún dato. Compruebe el cable USB, pruebe con otro puerto USB y vuelva a iniciar la captura.
error-weact-stream_stopped = La captura terminó antes de tiempo porque el ordenador no pudo seguir el ritmo del WeAct LogicAnalyzer. Todo lo capturado hasta ahora se conserva. Pruebe con una frecuencia de muestreo más baja y evite los concentradores y las estaciones de acoplamiento USB.
error-weact-firmware_invalid = El firmware del WeAct LogicAnalyzer incluido con este programa está dañado. Reinstale la aplicación.
error-rp2350b-access_denied = Este programa no tiene permiso para abrir el puerto serie del analizador lógico. Compruebe que su usuario puede usar puertos serie (en Linux, el grupo dialout) y vuelva a conectar el dispositivo.
error-rp2350b-port_busy = Otro programa está usando el puerto serie del analizador lógico. Cierre el otro programa e inténtelo de nuevo.
error-rp2350b-not_found = El analizador lógico ya no está. Compruebe el cable USB, vuelva a conectar el dispositivo y actualice la lista.
error-rp2350b-firmware_unsupported = Esta versión del programa no admite el firmware de este analizador lógico. Actualice el firmware (menú Captura, Reiniciar en el cargador, y copie el nuevo archivo de firmware a la unidad que aparece) o el programa e inténtelo de nuevo.
error-rp2350b-request_refused = El analizador lógico no aceptó estos ajustes de captura. Compruebe la frecuencia de muestreo, el disparador y las longitudes según lo que ofrece el dispositivo y empiece de nuevo.
error-rp2350b-stream_stopped = La captura terminó antes de tiempo. Todo lo capturado hasta ahora se conserva. Compruebe el cable USB, pruebe otro puerto USB y empiece la captura de nuevo.
error-rp2350b-protocol = El analizador lógico envió una respuesta que este programa no entiende. Vuelva a conectar el dispositivo e inténtelo de nuevo; si se repite, actualice el firmware.
error-rp2350b-timeout = El analizador lógico no respondió a tiempo. Compruebe el cable USB, vuelva a conectar el dispositivo e inténtelo de nuevo.
error-rp2350b-disconnected = Se desconectó el analizador lógico. Todo lo capturado hasta ahora se conserva. Vuelva a conectar el dispositivo y empiece de nuevo.
error-rp2350b-chain_incomplete = Falta una placa de la cadena de analizadores lógicos o no respondió. Compruebe que todas las placas de la cadena están conectadas a un puerto USB, vuelva a conectarla e inténtelo de nuevo.
error-rp2350b-chain_mismatch = Las placas de la cadena tienen versiones de firmware distintas. Actualice el firmware de todas a la misma versión (menú Captura, Reiniciar en el cargador) e inténtelo de nuevo.

### mcupro Logic16 clone

error-logic16-access_denied = El sistema no permite que este programa abra el clon mcupro Logic16. Compruebe que la regla de acceso (udev) de la documentación está instalada y luego desconecte y vuelva a conectar el dispositivo.
error-logic16-driver_missing = El clon mcupro Logic16 no usa el controlador WinUSB, por lo que no se puede abrir. Consulte la documentación para instalar WinUSB con Zadig y vuelva a conectar el dispositivo.
error-logic16-in_use = El clon mcupro Logic16 está siendo usado por otro programa. Cierre el otro programa (por ejemplo PulseView u otro programa de analizador lógico) e inténtelo de nuevo.
error-logic16-firmware_invalid = El firmware del clon mcupro Logic16 incluido con este programa está dañado. Reinstale la aplicación.
error-logic16-not_renumerated = El clon mcupro Logic16 no volvió tras cargar su firmware. Desconéctelo, espere unos segundos y vuelva a conectarlo.
error-logic16-preparing = El clon mcupro Logic16 todavía se está preparando. Espere un momento y vuelva a iniciar.
error-logic16-no_answer = El clon mcupro Logic16 no respondió tras cargar su firmware. Desconéctelo, espere unos segundos y vuelva a conectarlo.
error-logic16-unsupported_board = Esta placa compatible con Logic16 no es compatible con el programa: solo lo es el clon mcupro. Las demás variantes y el dispositivo original no se pueden usar con este programa.
error-logic16-no_data = El clon mcupro Logic16 no envió ningún dato. Compruebe el cable USB, pruebe con otro puerto USB y vuelva a iniciar la captura.
error-logic16-stream_stopped = La captura terminó antes de tiempo porque el ordenador no pudo seguir el ritmo del clon mcupro Logic16. Todo lo capturado hasta ahora se conserva. Pruebe con menos canales o una frecuencia de muestreo más baja, y evite los concentradores y las estaciones de acoplamiento USB.
error-host-tab_unload_failed = No se pudo conservar una pestaña en el disco, así que sigue en memoria. Compruebe que hay espacio libre en la carpeta de datos; el programa lo intentará más tarde.
error-host-tabs_file_damaged = No se pudieron restaurar las pestañas de la sesión anterior, así que el programa empieza con una pestaña Captura vacía. Los archivos que guardó no se ven afectados; ábralos de nuevo.
error-channel-name_taken = Ese nombre ya lo usa otro canal (los nombres se comparan sin distinguir mayúsculas y con las etiquetas predeterminadas de los canales sin nombre). Elija otro nombre.
error-channel-name_has_dot = El nombre de un canal no puede contener un punto, porque el punto separa un decodificador de su canal en nombres como pcf8574_1.P0. Elija un nombre sin punto.
error-bus-repeat = Dos líneas del bus tienen el mismo número. Elija líneas con números distintos. No se ha cambiado nada.
error-bus-other_prefix = Los nombres de las líneas no comparten un prefijo. Elija líneas cuyos nombres compartan un prefijo, como D0 a D7. No se ha cambiado nada.
error-bus-no_number = El nombre de una línea no termina en un número. Elija líneas con un número en el nombre, como D0 a D7, o cambie el nombre del canal. No se ha cambiado nada.
error-bus-in_bus = Un canal ya es una línea de un bus. Elija otras líneas o desagrupe primero ese bus. No se ha cambiado nada.
error-bus-too_wide = Las líneas abarcan más de 32 números. Elija líneas que abarquen como máximo 32 números. No se ha cambiado nada.
error-bus-too_few = Un bus necesita al menos dos líneas con el mismo prefijo. Seleccione las líneas que quiere agrupar o cambie el nombre de los canales. No se ha cambiado nada.
error-bus-name_has_dot = El nombre de un bus no puede contener un punto. Elija un nombre sin punto.
error-bus-name_taken = Ese nombre ya lo usa un canal o un bus. Las mayúsculas cuentan: Data y DATA son nombres distintos. Elija otro nombre.
error-bus-line_rename = Ese nombre rompería el bus del que este canal es una línea. Desagrupe primero el bus y después cambie el nombre del canal. No se ha cambiado nada.
error-bus-line_moved = Una línea de un bus se mueve con su bus. Arrastre la cabecera del bus o desagrupe primero el bus. No se ha cambiado nada.
error-bus-line_in_bus = Este canal es una línea de un bus, así que su pista sigue visible. Desagrupe primero el bus y después oculte el canal. No se ha cambiado nada.
error-bus-pick_value_lane = Un bus mostrado como valor solo puede llenar la primera línea de un bus de un decodificador. Elija un solo canal para esta línea o muestre el bus como líneas. No se ha cambiado nada.
error-decoder-pick_not_a_channel = Esa pista muestra los resultados de un decodificador, no un canal, así que no se asignó nada. Haga clic en la pista de un canal o pulse Escape para dejar de elegir.
error-decoder-text_invalid = El texto tiene errores, así que no se cambió nada. Revise los lugares marcados, corríjalos y vuelva a aplicar el texto.
error-decoder-input_in_use = La entrada está en uso, así que no se cambió nada. Quítela primero de las fórmulas o elija un nombre que no tenga otra entrada o salida.
