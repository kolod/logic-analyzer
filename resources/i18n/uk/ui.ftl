### status: draft
### Чернетка, перекладена машинним способом; потребує перевірки носієм української мови.

### Застосунок

app-title = Logic Analyzer

### Стан і результати захоплення

status-idle = Очікування
status-capturing = Триває захоплення
status-saving = Збереження
status-loading = Завантаження
status-cropping = Видалення даних
status-closing = Закриття
status-memory = { $used } / { $limit }
end-reason-completed = Захоплення завершено
end-reason-stopped = Зупинено вами
end-reason-memory-limit = Досягнуто обмеження пам'яті
end-reason-disconnected = Пристрій від'єднано
end-reason-device-error = Помилка пристрою
end-reason-samples-lost = Завершено з утраченими відліками
end-reason-loaded = Завантажено з файлу
notice-device-removed = Вибраний пристрій «{ $text }» більше недоступний, тому вибрано типовий пристрій.

### Меню

menu-file = Файл
menu-file-new = Нове захоплення
menu-file-close-tab = Закрити вкладку
menu-file-quit = Вийти
menu-capture = Захоплення
menu-capture-start = Почати
menu-capture-stop = Зупинити
menu-capture-restart-device = Перезапустити пристрій
menu-capture-bootloader = Перезапуск у завантажувач
menu-capture-keep = Залишити в новій вкладці

### Панель інструментів, вигляд і діалоги

toolbar-device = Пристрій
toolbar-rate = Частота дискретизації (Гц)
toolbar-rate-choice = Частота дискретизації
toolbar-seed = Зерно
toolbar-seed-random = випадкове
toolbar-profile = Сигнал
profile-sparse = Рідкісний
profile-normal = Звичайний
profile-dense = Щільний
toolbar-start = Почати
toolbar-stop = Зупинити
status-simulated = Симульовано
status-incomplete = Неповне
status-unsaved = Незбережені зміни
view-no-capture = Захоплення ще немає. Виберіть пристрій і натисніть «Почати».
view-empty = У захопленні немає відліків.
view-cannot-draw = Сигнали неможливо намалювати.
channel-default = Канал { $number }
# The short mark of the lane of a virtual channel that is too low for its identifier under the name.
lane-virtual = вірт
dialog-unsaved-title = Незбережене захоплення
dialog-unsaved-body = Захоплення не збережено. Що з ним зробити?
dialog-save = Зберегти
dialog-discard = Відкинути
dialog-cancel = Скасувати

### Вигляд і канали

menu-view = Вигляд
menu-view-zoom-in = Збільшити
menu-view-zoom-out = Зменшити
menu-view-fit = Показати все
menu-view-start = До початку
menu-view-end = До кінця
menu-view-pan-left = Прокрутити ліворуч
menu-view-pan-right = Прокрутити праворуч
menu-view-page-left = Сторінка назад
menu-view-page-right = Сторінка вперед
menu-capture-follow = Стежити за новими даними
channel-reset = Скинути

### Повідомлення

notice-dismiss = Закрити
notice-dismiss-all = Закрити всі
notice-log = Показати розташування журналу
notice-list = Повідомлення
menu-help = Довідка
menu-help-log = Показати розташування журналу

### Позначки та вимірювання

menu-markers = Позначки
menu-markers-place-single = Поставити одиночну позначку
menu-markers-place-pair = Поставити парну позначку
menu-markers-cancel = Скасувати розміщення
menu-markers-previous = Попередня позначка
menu-markers-next = Наступна позначка
menu-markers-remove = Видалити позначку
menu-markers-remove-all = Видалити всі позначки
menu-markers-snap = Прилипати до переходів
panel-markers = Позначки
marker-single-add = Одиночна позначка
marker-pair-add = Парна позначка
marker-empty = Позначок немає. Додайте їх кнопками вгорі.
marker-placing-single = Клацніть, щоб поставити позначку. Esc скасовує.
marker-placing-pair-first = Клацніть, щоб поставити перший кінець пари. Esc скасовує.
marker-placing-pair-second = Клацніть, щоб поставити другий кінець. Esc скасовує.
marker-zoomed-in = Наближено, щоб знайти перехід. Вигляд повернеться після кліку або Esc.
marker-limit = Досягнуто ліміту в 64 позначки. Видаліть одну, щоб додати іншу.
marker-delete = Видалити
marker-comment = Коментар
marker-make-pair = Утворити пару
marker-join-hint = Клацніть другий одиночний маркер. Esc скасовує.
marker-action-origin = Рахувати час звідси
marker-action-origin-reset = Час рахується від початку
marker-action-cut-left = Видалити дані ліворуч
marker-action-cut-right = Видалити дані праворуч
marker-action-scroll = Прокрутити до неї
marker-action-trim = Обрізати до пари
marker-action-fit = Підігнати вигляд під пару
marker-action-split = Перетворити на дві одиночні позначки
marker-cut-disabled-running = Неможливо під час захоплення
marker-cut-disabled-nothing = З цього боку нічого видаляти
marker-cut-pair-removed = Пари, у яких лишився лише один кінець, видалено: { $text }.
dialog-crop-title = Видалити дані?
dialog-crop-left-body = Дані ліворуч від позначки буде видалено: { $lost } ({ $percent } %). Залишиться { $kept }. Це неможливо скасувати.
dialog-crop-right-body = Дані праворуч від позначки буде видалено: { $lost } ({ $percent } %). Залишиться { $kept }. Це неможливо скасувати.
dialog-crop-pair-body = Буде збережено лише дані між кінцями пари: { $kept }. Буде видалено { $lost } ({ $percent } %). Це неможливо скасувати.
dialog-crop-confirm = Видалити
dialog-cropping = Видалення даних
marker-colour-0 = Червоний
marker-colour-1 = Бурштиновий
marker-colour-2 = Зелений
marker-colour-3 = Бірюзовий
marker-colour-4 = Синій
marker-colour-5 = Фіолетовий
marker-colour-6 = Рожевий
marker-colour-7 = Сірий
panel-capture = Захоплення
panel-view-capture = Налаштування захоплення
panel-view-decoders = Декодери
panel-view-markers = Маркери та вимірювання
capture-length-seconds = Тривалість (секунди)
capture-length-samples = Відліків: { $count }
capture-length-invalid = Введіть тривалість у секундах, наприклад 2,5.
capture-length-decimals = Не більше дев'яти цифр після коми.
capture-length-small = Це менше за один відлік за такої частоти дискретизації.
capture-length-large = Це довше, ніж може бути захоплення.
capture-length-no-rate = Спершу встановіть частоту дискретизації.
# Тригер захоплення (показується для пристрою, що його має).
trigger-type = Тригер
trigger-none = Без тригера
trigger-level-low = Рівень: низький
trigger-level-high = Рівень: високий
trigger-rising = Зростаючий фронт
trigger-falling = Спадний фронт
trigger-any = Будь-який фронт
trigger-pattern = Шаблон
trigger-fast-pattern = Швидкий шаблон
trigger-channel = Канал тригера (перший канал шаблону)
trigger-pattern-levels = Рівні шаблону, спершу перший канал (0 або 1)
capture-pre-trigger = Відліків до тригера
capture-after-trigger = Відліків після тригера: { $count }
capture-bursts = Пакети (0 — одне захоплення)
# Ланцюжки плат, що захоплюють разом (показуються, коли під'єднано плату, яку можна з'єднати).
chain-title = Ланцюжки плат
chain-help = З'єднані дротами плати захоплюють як один пристрій. Виберіть плати по порядку; перша — ведуча.
chain-name = Назва ланцюжка
chain-create = Створити ланцюжок
chain-remove = Видалити
chain-shift = Зсув
chain-master = Ведуча
chain-slave = Ведена
chain-no-boards = Немає вільної плати для ланцюжка.
chain-board-missing = (не під'єднано)
capture-channels = Канали для запису
capture-channels-all = Всі
capture-channels-none = Жоден
capture-no-channel = Жодного каналу не вибрано: виберіть хоча б один, щоб почати.

### Файли сесій

menu-file-open = Відкрити…
menu-file-save = Зберегти
menu-file-save-as = Зберегти як…
menu-file-recent = Нещодавні файли
menu-file-recent-empty = Немає нещодавніх файлів
menu-file-recent-missing = (немає файлу)
menu-file-recent-remove-missing = Прибрати недоступні записи
menu-file-recent-clear = Очистити список
dialog-saving = Збереження сесії…
dialog-opening = Відкриття сесії…
dialog-open-title = Відкрити сесію
dialog-save-title = Зберегти сесію
dialog-filter-session = Сесії логічного аналізатора
title-untitled = Захоплення без назви
notice-view-newer = Налаштування вигляду в цьому файлі походять із новішої версії й не були застосовані. Вони залишаються у файлі без змін.

### Налаштування та інформація

menu-file-settings = Налаштування…
menu-view-scale-up = Збільшити інтерфейс
menu-view-next-tab = Наступна вкладка
menu-view-previous-tab = Попередня вкладка
menu-view-scale-down = Зменшити інтерфейс
menu-view-sample-marks = Показувати мітки відліків
menu-help-about = Про програму
settings-title = Налаштування
settings-unsaved-title = Незбережений запис
settings-remember-choice = Запам'ятати вибір
settings-language = Мова
settings-theme = Тема
theme-system = Як у системі
theme-light = Світла
theme-dark = Темна
theme-high-contrast = Висока контрастність
settings-scale = Масштаб інтерфейсу
settings-memory = Ліміт пам’яті захоплення
settings-memory-unit = МіБ
settings-memory-note = Застосовується до наступного захоплення.
settings-memory-invalid = Введіть ціле число МіБ від { $min } до { $max }.
dialog-close = Закрити
about-title = Про програму
about-body = Logic Analyzer { $version }. Записує цифрові сигнали та показує їх на часовій шкалі; змодельований пристрій дозволяє спробувати програму без обладнання.
about-license = Вільне програмне забезпечення за ліцензією GNU General Public License, версія 3.

### Decoders: the sample decoder
decoder-sample-clocked-bits-name = Тактовані біти
decoder-sample-clocked-bits-description = Читає біти з лінії даних за фронтами тактової лінії та збирає їх у байти. Зразковий декодер, що показує можливості декодерів.
decoder-sample-clocked-bits-signal-clock = Такт
decoder-sample-clocked-bits-signal-data = Дані
decoder-sample-clocked-bits-option-clock_edge = Фронт такту
decoder-sample-clocked-bits-choice-clock_edge-rising = Зростаючий
decoder-sample-clocked-bits-choice-clock_edge-falling = Спадний
decoder-sample-clocked-bits-option-bit_order = Порядок бітів
decoder-sample-clocked-bits-choice-bit_order-msb = Старший біт першим
decoder-sample-clocked-bits-choice-bit_order-lsb = Молодший біт першим
decoder-sample-clocked-bits-option-bits = Бітів у байті
decoder-sample-clocked-bits-option-idle = Межа простою (відліків)
ann-sample-clocked-bits-byte = Байт { $value }
ann-sample-clocked-bits-bit = Біт { $value }
ann-sample-clocked-bits-incomplete = Неповний байт: { $value } бітів
ann-sample-clocked-bits-gap = Тут втрачено відліки

### Decoders: I2C
decoder-i2c-name = I2C
decoder-i2c-description = Читає шину I2C (два дроти, такт і дані): адресу, байти та підтвердження кожної транзакції.
decoder-i2c-signal-scl = Такт (SCL)
decoder-i2c-signal-sda = Дані (SDA)
decoder-i2c-option-address = Запис адреси
decoder-i2c-choice-address-addr7 = 7-бітна адреса (без біта напрямку)
decoder-i2c-choice-address-addr8 = 8-бітне значення (з бітом напрямку)
decoder-i2c-option-radix = Система числення
decoder-i2c-choice-radix-hex = Шістнадцяткова
decoder-i2c-choice-radix-dec = Десяткова
decoder-i2c-choice-radix-bin = Двійкова
ann-i2c-start = Старт
ann-i2c-repeated-start = Повторний старт
ann-i2c-stop = Стоп
ann-i2c-transaction-write = Запис до { $value }
ann-i2c-transaction-read = Читання з { $value }
ann-i2c-transaction-write-long = Запис до { $value }: { $second }
ann-i2c-transaction-read-long = Читання з { $value }: { $second }
ann-i2c-address-write = Адреса { $value } (запис)
ann-i2c-address-read = Адреса { $value } (читання)
ann-i2c-data = Дані { $value }
ann-i2c-ack = ACK
ann-i2c-nak = NAK
ann-i2c-incomplete = Незавершена транзакція
ann-i2c-error-byte-cut = Байт обірвано після { $value } бітів
ann-i2c-error-address-nak = Адресу { $value } не підтверджено
ann-i2c-error-data-nak = Дані { $value } не підтверджено
ann-i2c-error-empty = Порожня транзакція: немає адреси
ann-i2c-error-gap = Тут втрачено відліки

decoder-spi-name = SPI
decoder-spi-description = Читає шину SPI (такт, дозвіл і одна або дві лінії даних): кадри та слова кожної передачі зі значенням на кожній лінії даних.
decoder-spi-signal-mosi = Вихід даних (MOSI, необов’язково)
decoder-spi-signal-miso = Вхід даних (MISO, необов’язково)
decoder-spi-signal-clk = Такт (SCLK)
decoder-spi-signal-enable = Дозвіл (вибір мікросхеми, необов’язково)
decoder-spi-option-order = Порядок бітів
decoder-spi-option-bits = Бітів у слові (від 1 до 64)
decoder-spi-option-cpol = Полярність такту (CPOL)
decoder-spi-option-cpha = Фаза такту (CPHA)
decoder-spi-option-enable-active = Лінія дозволу
decoder-spi-choice-order-msb = Спершу старший біт
decoder-spi-choice-order-lsb = Спершу молодший біт
decoder-spi-choice-cpol-0 = CPOL = 0: у спокої такт низький
decoder-spi-choice-cpol-1 = CPOL = 1: у спокої такт високий
decoder-spi-choice-cpha-0 = CPHA = 0: дані читаються за першим фронтом такту
decoder-spi-choice-cpha-1 = CPHA = 1: дані читаються за другим фронтом такту
decoder-spi-choice-enable-active-low = Активний низький
decoder-spi-choice-enable-active-high = Активний високий
ann-spi-word-mosi-full = MOSI: { $value }
ann-spi-word-mosi = { $value }
ann-spi-word-mosi-bare = { $second }
ann-spi-word-miso-full = MISO: { $value }
ann-spi-word-miso = { $value }
ann-spi-word-miso-bare = { $second }
ann-spi-word-incomplete = Неповне слово: { $second } бітів ({ $value })
ann-spi-error-clock-not-idle-low = Такт не був низьким (рівень спокою), коли почався кадр
ann-spi-error-clock-not-idle-high = Такт не був високим (рівень спокою), коли почався кадр
ann-spi-error-gap = Тут втрачено відліки
ann-spi-enable-start = Початок кадру
ann-spi-enable-end = Кінець кадру
ann-spi-clock-sample = Біт прочитано

decoder-uart-name = UART
decoder-uart-description = Читає послідовну лінію (один провід, без такту): кадри зі стартовим бітом, даними, парітетом і стоп-бітами зі вказаною швидкістю, з байтом кожного.
decoder-uart-signal-line = Лінія
decoder-uart-option-baud = Швидкість (бод)
decoder-uart-option-data-bits = Бітів даних (від 5 до 9)
decoder-uart-option-parity = Парітет
decoder-uart-option-stop-bits = Стоп-біти
decoder-uart-option-order = Порядок бітів
decoder-uart-option-invert = Сигнал інвертовано
decoder-uart-option-mode = Режим
decoder-uart-choice-parity-none = Немає
decoder-uart-choice-parity-even = Парний
decoder-uart-choice-parity-odd = Непарний
decoder-uart-choice-parity-mark = Маркер (завжди 1)
decoder-uart-choice-parity-space = Прогалина (завжди 0)
decoder-uart-choice-stop-1 = 1 стоп-біт
decoder-uart-choice-stop-1-5 = 1,5 стоп-біта
decoder-uart-choice-stop-2 = 2 стоп-біти
decoder-uart-choice-order-lsb = Спершу молодший біт
decoder-uart-choice-order-msb = Спершу старший біт
decoder-uart-choice-mode-normal = Звичайний
decoder-uart-choice-mode-address-msb0 = Адреса, коли старший біт дорівнює 0
decoder-uart-choice-mode-address-msb1 = Адреса, коли старший біт дорівнює 1
ann-uart-char-full = { $value } { $third }
ann-uart-char = { $value }
ann-uart-char-bare = { $second }
ann-uart-byte-full = { $value }
ann-uart-byte = { $value }
ann-uart-byte-bare = { $second }
ann-uart-address-full = Адреса { $value }
ann-uart-address = { $value }
ann-uart-address-bare = { $second }
ann-uart-data-full = Дані { $value }
ann-uart-data = { $value }
ann-uart-data-bare = { $second }
ann-uart-break = Брейк
ann-uart-incomplete = Неповний кадр
ann-uart-error-parity = Помилка парітету
ann-uart-error-framing = Помилка кадру
ann-uart-error-baud-too-high = Швидкість занадто висока для частоти дискретизації захоплення
ann-uart-error-gap = Тут втрачено відліки
ann-uart-start = Старт
ann-uart-bit-read = Біт прочитано
decoder-modbus-name = Modbus RTU
decoder-modbus-description = Читає результати одного чи двох UART-декодерів: лінію майстра (запити) і лінію підлеглого (відповіді). Ділить байти на повідомлення за паузами протоколу, перевіряє CRC, зіставляє запити з відповідями та читає дані поширених функцій.
decoder-modbus-input-tx = Лінія майстра (декодер TX)
decoder-modbus-input-rx = Лінія підлеглого (декодер RX)
decoder-modbus-option-silence-us = Пауза між повідомленнями (мкс, 0 = автоматично)
decoder-modbus-option-check = Перевіряти контрольне значення
decoder-modbus-option-registers = Показ регістрів
decoder-modbus-choice-registers-hex = Шістнадцяткові
decoder-modbus-choice-registers-dec = Десяткові
ann-modbus-req-3-full = { $value }: Читання регістрів зберігання, { $third } з { $second }
ann-modbus-req-3 = Читання регістрів зберігання
ann-modbus-req-3-bare = { $value } · F03
ann-modbus-rsp-3-full = { $value }: { $second } регістрів: { $third }
ann-modbus-rsp-3 = Читання регістрів зберігання
ann-modbus-rsp-3-bare = { $value } · F03
ann-modbus-req-1-full = { $value }: Читання котушок, { $third } з { $second }
ann-modbus-req-1 = Читання котушок
ann-modbus-req-1-bare = { $value } · F01
ann-modbus-req-2-full = { $value }: Читання дискретних входів, { $third } з { $second }
ann-modbus-req-2 = Читання дискретних входів
ann-modbus-req-2-bare = { $value } · F02
ann-modbus-req-4-full = { $value }: Читання вхідних регістрів, { $third } з { $second }
ann-modbus-req-4 = Читання вхідних регістрів
ann-modbus-req-4-bare = { $value } · F04
ann-modbus-req-5-full = { $value }: Запис однієї котушки { $second } = { $third }
ann-modbus-req-5 = Запис однієї котушки
ann-modbus-req-5-bare = { $value } · F05
ann-modbus-req-6-full = { $value }: Запис одного регістра { $second } = { $third }
ann-modbus-req-6 = Запис одного регістра
ann-modbus-req-6-bare = { $value } · F06
ann-modbus-req-15-full = { $value }: Запис кількох котушок, { $third } з { $second }
ann-modbus-req-15 = Запис кількох котушок
ann-modbus-req-15-bare = { $value } · F15
ann-modbus-req-16-full = { $value }: Запис кількох регістрів, { $third } з { $second }
ann-modbus-req-16 = Запис кількох регістрів
ann-modbus-req-16-bare = { $value } · F16
ann-modbus-req-22-full = { $value }: Запис регістра з маскою { $second }, маски { $third }
ann-modbus-req-22 = Запис регістра з маскою
ann-modbus-req-22-bare = { $value } · F22
ann-modbus-req-23-full = { $value }: Читання/запис кількох регістрів: читання { $second }, запис { $third }
ann-modbus-req-23 = Читання/запис кількох регістрів
ann-modbus-req-23-bare = { $value } · F23
ann-modbus-req-43-full = { $value }: Читання ідентифікації пристрою, категорія { $second }, з об'єкта { $third }
ann-modbus-req-43 = Читання ідентифікації пристрою
ann-modbus-req-43-bare = { $value } · F43
ann-modbus-rsp-1-full = { $value }: { $second } байтів (котушок): { $third }
ann-modbus-rsp-1 = Читання котушок
ann-modbus-rsp-1-bare = { $value } · F01
ann-modbus-rsp-2-full = { $value }: { $second } байтів (входів): { $third }
ann-modbus-rsp-2 = Читання дискретних входів
ann-modbus-rsp-2-bare = { $value } · F02
ann-modbus-rsp-4-full = { $value }: { $second } регістрів: { $third }
ann-modbus-rsp-4 = Читання вхідних регістрів
ann-modbus-rsp-4-bare = { $value } · F04
ann-modbus-rsp-5-full = { $value }: Запис однієї котушки { $second }: { $third }
ann-modbus-rsp-5 = Запис однієї котушки
ann-modbus-rsp-5-bare = { $value } · F05
ann-modbus-rsp-6-full = { $value }: Запис одного регістра { $second }: { $third }
ann-modbus-rsp-6 = Запис одного регістра
ann-modbus-rsp-6-bare = { $value } · F06
ann-modbus-rsp-15-full = { $value }: Запис кількох котушок з { $second }: { $third }
ann-modbus-rsp-15 = Запис кількох котушок
ann-modbus-rsp-15-bare = { $value } · F15
ann-modbus-rsp-16-full = { $value }: Запис кількох регістрів з { $second }: { $third }
ann-modbus-rsp-16 = Запис кількох регістрів
ann-modbus-rsp-16-bare = { $value } · F16
ann-modbus-rsp-22-full = { $value }: Запис регістра з маскою { $second }: { $third }
ann-modbus-rsp-22 = Запис регістра з маскою
ann-modbus-rsp-22-bare = { $value } · F22
ann-modbus-rsp-23-full = { $value }: { $second } регістрів: { $third }
ann-modbus-rsp-23 = Читання/запис кількох регістрів
ann-modbus-rsp-23-bare = { $value } · F23
ann-modbus-rsp-43-full = { $value }: Читання ідентифікації пристрою: { $second } об'єктів, рівень відповідності { $third }
ann-modbus-rsp-43 = Читання ідентифікації пристрою
ann-modbus-rsp-43-bare = { $value } · F43
ann-modbus-fn-other-full = { $value }: Функція { $second }, { $third } байтів
ann-modbus-fn-other = Функція { $second }
ann-modbus-fn-other-bare = { $value } · { $second }
ann-modbus-exception-1-full = { $value }: Функція { $second } не вдалася: Недопустима функція
ann-modbus-exception-1 = Недопустима функція
ann-modbus-exception-1-bare = { $value } · { $third }
ann-modbus-exception-2-full = { $value }: Функція { $second } не вдалася: Недопустима адреса даних
ann-modbus-exception-2 = Недопустима адреса даних
ann-modbus-exception-2-bare = { $value } · { $third }
ann-modbus-exception-3-full = { $value }: Функція { $second } не вдалася: Недопустиме значення даних
ann-modbus-exception-3 = Недопустиме значення даних
ann-modbus-exception-3-bare = { $value } · { $third }
ann-modbus-exception-4-full = { $value }: Функція { $second } не вдалася: Збій пристрою
ann-modbus-exception-4 = Збій пристрою
ann-modbus-exception-4-bare = { $value } · { $third }
ann-modbus-exception-5-full = { $value }: Функція { $second } не вдалася: Підтвердження
ann-modbus-exception-5 = Підтвердження
ann-modbus-exception-5-bare = { $value } · { $third }
ann-modbus-exception-6-full = { $value }: Функція { $second } не вдалася: Пристрій зайнятий
ann-modbus-exception-6 = Пристрій зайнятий
ann-modbus-exception-6-bare = { $value } · { $third }
ann-modbus-exception-8-full = { $value }: Функція { $second } не вдалася: Помилка парності пам'яті
ann-modbus-exception-8 = Помилка парності пам'яті
ann-modbus-exception-8-bare = { $value } · { $third }
ann-modbus-exception-10-full = { $value }: Функція { $second } не вдалася: Шлюз недоступний
ann-modbus-exception-10 = Шлюз недоступний
ann-modbus-exception-10-bare = { $value } · { $third }
ann-modbus-exception-11-full = { $value }: Функція { $second } не вдалася: Ціль шлюзу не відповідає
ann-modbus-exception-11 = Ціль шлюзу не відповідає
ann-modbus-exception-11-bare = { $value } · { $third }
ann-modbus-exception-other-full = { $value }: Функція { $second } не вдалася: Виняток { $third }
ann-modbus-exception-other = Виняток { $third }
ann-modbus-exception-other-bare = { $value } · { $third }
ann-modbus-short-full = { $value } байтів: закоротке
ann-modbus-short = Закоротке
ann-modbus-short-bare = { $value }
ann-modbus-long = Понад 256 байтів
ann-modbus-incomplete = Неповне повідомлення
ann-modbus-error-crc = Контрольне значення { $value }, очікувалося { $second }
ann-modbus-error-line = Байт пошкоджено на лінії
ann-modbus-error-mismatch = Відповідь не відповідає запиту
ann-modbus-error-no-answer = Без відповіді
ann-modbus-error-not-bytes = Кадр не має 8 біт
ann-modbus-error-bad-layout = Дані не відповідають функції

### Decoders: menu, panel and the selected annotation
menu-decoders = Декодери
menu-decoders-add = Додати декодер
menu-decoders-previous = Попередня анотація
menu-decoders-next = Наступна анотація
menu-decoders-goto = Перейти до вибраної анотації
panel-decoders = Декодери
decoders-add = Додати декодер
decoders-empty = Декодерів ще немає. Додайте один, щоб побачити, що кажуть сигнали.
decoders-need-capture = Спершу захопіть або відкрийте сигнали.
decoder-state-waiting = Очікує
decoder-state-running = Працює
decoder-state-finished = Завершено
decoder-state-cancelled = Скасовано
decoder-state-failed = Збій
decoder-needs-channels = Оберіть канали, щоб почати декодування.
decoder-needs-inputs = Оберіть декодери, з яких читати, щоб почати декодування.
decoder-input-none = — немає —
decoder-channel-none = (немає)
decoder-channel-unavailable = { $name } (не записується)
decoder-channel-group-constants = Константи
decoder-channel-group-physical = Канали
decoder-channel-group-instance = { $name } · { $prefix }
channel-picker-unassigned = не призначено
channel-picker-filter = Введіть, щоб відфільтрувати
channel-picker-pick = Вибрати доріжку у вікні сигналів (Escape скасовує)
decoder-bus-remove-line = Прибрати останню лінію
decoder-bus-fill-following = Заповнити наступними каналами
decoder-bus-fill-names = Заповнити за іменами
channel-picker-no-match = Жоден канал не підходить
channel-picker-used-by = використовує { $name }
channel-picker-recognised = знайдено за назвою
decoder-channels-unrecorded = Канал цього декодера не записується, тому декодер не запускається.
decoder-annotations = Анотацій: { $number }
decoder-incomplete = Неповні результати

### Decoders: the simulation of signals that are valid for a decoder
decoder-generator-errors = Навмисно додавати помилки в змодельовані сигнали
decoder-generator-rate = Приблизно кожен такий за рахунком байт обривається

### Decoders: running, cancelling and the memory limit
decoder-cancel = Скасувати
# The button in the header of a decoder that opens the list of the channels it publishes.
settings-decoder-memory = Обмеження пам'яті для результатів декодерів
settings-decoder-memory-note = Спільне для всіх декодерів. Діє з наступного проходу.

### Decoders: stacking
decoder-source = Читає з
decoder-source-capture = Захоплення
dialog-remove-decoder-title = Прибрати декодер
dialog-remove-decoder-body = Інші декодери читають з цього. Якщо його прибрати, їх буде прибрано теж. Захоплення це не зачіпає.
dialog-remove-decoder-confirm = Прибрати всі

### Decoders: saving and opening
notice-decoders-newer = У цьому файлі є декодери з новішої версії застосунку. Їх збережено як є й не показано; захоплення відкривається як зазвичай.
notice-layout-newer = Цей файл містить висоту сигналів, збережену новішою версією застосунку. Її збережено без змін і не показано; захоплення відкривається з автоматичною висотою.
notice-virtual-lanes-newer = Віртуальні канали, показані в цьому файлі, збережено новішою версією, тому їх не показано. Вони залишаються у файлі без змін.
notice-virtual-lanes-dropped = Показаних віртуальних каналів, яких немає серед декодерів чи каналів цього файлу: { $text }. Їх не показано.
notice-buses-newer = Шини в цьому файлі збережено новішою версією, тому їх не показано. Вони лишаються у файлі без змін.
notice-buses-changed = Шини, які не вдалося відновити такими, як їх збережено: { $text }. Відсутні лінії прибрано, а шину, яку назви каналів більше не утворюють або в якій лишилося менше двох ліній, розгруповано.
notice-buses-decoder-removed = Видалений декодер забрав свої канали з цих шин: { $text }. Шину, в якій лишилося менше двох ліній, розгруповано.
notice-source-removed = { $text } видалено: у декодерів, що читали його канали, ці ролі тепер порожні. Виберіть для них інші канали.
notice-outputs-removed = Формули, яку читали інші декодери, більше немає, тож вони втратили цей канал: { $text }. Виберіть для них інші канали.
notice-channel-names-cleared = Деякі назви каналів цього файлу більше не дозволені (назва, що повторюється, або з крапкою), тому ці канали показують типові підписи: { $text }. Перейменуйте їх, якщо потрібно.
notice-results-outdated = Збережені результати цих декодерів зроблено їхньою попередньою версією, тому вони декодуються знову: { $text }.
settings-save-decoder-results = Зберігати результати декодування разом із сеансом
settings-save-decoder-results-note = Файл стає більшим. Без цього декодери запускаються знову, коли файл відкривають.

### Tabs
tabs-capture = Захоплення
tabs-unsaved-capture = { $rate }, { $length }
tabs-untitled = Без імені { $number }
tabs-keep = Залишити це захоплення в окремій вкладці
tabs-close = Закрити
tabs-clear = Очистити
tabs-copy = Копіювати до
tabs-copy-decoders = Декодери
tabs-copy-channels = Налаштування каналів
tabs-copy-all = Усі налаштування
tabs-locked = Вкладки не можна перемикати, поки триває захоплення або робота з файлом
notice-tab-restore-failed = Вкладку з попереднього запуску не вдалося відновити, її показано порожньою: { $text }
dialog-close-tab-title = Закрити вкладку?
dialog-close-tab-body = Вкладку «{ $text }» не збережено. Що з нею зробити?
dialog-close-failed-title = Вкладки не вдалося зберегти
dialog-close-failed-body = Ці вкладки не вдалося зберегти для наступного запуску: { $text }. Збережіть їх у файли, закрийте все одно й втратьте їх або поверніться.
dialog-close-anyway = Закрити все одно
dialog-overwrite-open-title = Замінити відкритий файл?
dialog-overwrite-open-body = Файл «{ $text }» відкрито в іншій вкладці. Збереження сюди замінить його; та вкладка й далі показує свої дані.
dialog-overwrite-open-confirm = Замінити

notice-unknown-option = Ці параметри командного рядка невідомі й пропущені: { $text }. Файли, названі в командному рядку, все одно відкриваються.
status-files-waiting = { $count ->
    [one] { FORMAT_NUMBER($count) } файл чекає
    [few] { FORMAT_NUMBER($count) } файли чекають
   *[many] { FORMAT_NUMBER($count) } файлів чекають
}
instance-unreachable-title = Logic Analyzer уже запущено
instance-unreachable-body = Logic Analyzer уже запущено, але він не відповідає, тож файл не вдалося в ньому відкрити. Перейдіть до його вікна або закрийте його (чи завершіть у диспетчері завдань) і спробуйте ще раз.
decoder-pcf8574-name = Розширювач портів I2C
decoder-pcf8574-description = Читає результати декодера I2C і стежить за вісьмома виводами P0–P7 мікросхеми PCF8574 або PCF8574A: кожен байт, записаний у мікросхему, задає їх, кожен прочитаний байт їх показує. Виводи — віртуальні канали, які можуть читати інші декодери.
decoder-pcf8574-chip = Мікросхема
decoder-pcf8574-chip-pcf8574 = PCF8574 (0x20–0x27)
decoder-pcf8574-chip-pcf8574a = PCF8574A (0x38–0x3F)
decoder-pcf8574-address = Виводи адреси A2 A1 A0
decoder-parallel-name = Паралельна шина
decoder-parallel-description = Читає паралельну шину (лінії даних і адреси, строби читання й запису, вибір мікросхеми та керівні лінії): один цикл на кожному фронті вибірки строба, з напрямком, адресою й даними. Пресет задає рівні та фронти відомої шини й знаходить її лінії за назвами.
decoder-logic-name = Логічні вирази
decoder-logic-description = Обчислює канали з каналів за формулами підмножини VHDL (and, or, xor, not, зрізи, порівняння, when … else). Кожен вихід — канал, який можна показати доріжкою й читати іншими декодерами; входи знаходяться за назвами.
decoder-logic-option-formulas = Формули
logic-apply = Застосувати
logic-inputs = Входи
logic-not-applied = Зміни не застосовано
logic-input-name = Ім'я нового входу
logic-input-add = Додати вхід
logic-input-name-invalid = Формули не можуть використати це ім'я: латинська літера, далі літери, цифри й одинарні підкреслення, щонайбільше 16 символів, і не зарезервоване слово.
logic-input-name-taken = Це ім'я вже має інший вхід або вихід.
logic-input-rename = Перейменувати на…
logic-input-remove = Видалити вхід
logic-input-to-choose = Треба вибрати: нічого не обчислюється, доки кожна лінія не має каналу.
logic-error-syntax = Очікувалося { $expected ->
    [value] значення
    [name] ім'я
    [number] число
    [bit] '0' або '1'
    [assign] «<=»
    [semicolon] «;»
    [close] «)»
    [else] «else»
    [downto] «downto»
    [quote] «"»
   *[formula] формулу
}, а знайдено { $at ->
    [end] кінець тексту
    [line-end] кінець рядка
   *[token] «{ $found }»
}.
logic-error-mixed = Для «{ $first }» і «{ $second }» потрібні дужки, які покажуть, що виконується першим.
logic-error-chain = «{ $operator }» не можна писати ланцюжком: додайте дужки.
logic-error-reserved = «{ $name }» — зарезервоване слово, воно не може бути ім'ям.
logic-error-name = «{ $name }» — неправильне ім'я: латинська літера, далі літери, цифри й поодинокі підкреслення, щонайбільше 16 символів.
logic-error-bits = { $text } — неправильний бітовий рядок: від 1 до 32 бітів з 0 і 1 або шістнадцяткові цифри після x.
logic-error-downto = Пишіть індекси від старшого до молодшого через «downto».
logic-error-index = { $name }({ $index }) виходить за межі входу, у якого { $width } ліній.
logic-error-width = Сторони мають { $left } і { $right } бітів: порівнюйте значення однакової ширини.
logic-error-not-bit = «{ $name }» має кілька ліній: візьміть одну за індексом або порівняйте з бітовим рядком.
logic-error-twice = «{ $name }» присвоєно двічі.
logic-error-order = «{ $name }» використано раніше за його формулу: перенесіть ту формулу вище.
logic-error-input-output = «{ $name }» — ім'я входу, воно не може бути виходом.
logic-error-too-many = Перевищено межу { $limit }: щонайбільше 32 виходи, 32 лінії в одному вході й 96 ліній входів загалом.
logic-error-too-deep = Вкладеність глибша за { $limit }: розділіть формулу.
logic-error-too-long = Текст довший за { $limit } байтів.
logic-error-more = Ще проблем не показано: { $count }.
decoder-parallel-bus-d = Дані (D)
decoder-parallel-bus-a = Адреса (A, необов’язково)
decoder-parallel-signal-rd = Строб читання (RD, необов’язково)
decoder-parallel-signal-wr = Строб запису (WR, необов’язково)
decoder-parallel-signal-iord = Строб читання вводу-виводу (IORD, необов’язково)
decoder-parallel-signal-iowr = Строб запису вводу-виводу (IOWR, необов’язково)
decoder-parallel-signal-e = Строб дозволу (E, необов’язково)
decoder-parallel-signal-psen = Дозвіл пам’яті програм (PSEN, необов’язково)
decoder-parallel-signal-ale = Фіксація адреси (ALE, необов’язково)
decoder-parallel-signal-rw = Читання/запис (R/W, необов’язково)
decoder-parallel-signal-cs = Вибір мікросхеми (CS, необов’язково)
decoder-parallel-signal-io-m = Ввід-вивід чи пам’ять (IO/M, необов’язково)
decoder-parallel-signal-rs = Вибір регістра (RS, необов’язково)
decoder-parallel-signal-ready = Готовність (READY, необов’язково)
decoder-parallel-option-preset = Пресет
decoder-parallel-preset-none = Немає
decoder-parallel-preset-memory = Пам’ять (RD, WR, CS активні низьким)
decoder-parallel-preset-i8080 = Intel 8080 (IO/M)
decoder-parallel-preset-m6800 = Motorola 6800 (E, R/W)
decoder-parallel-preset-i8051 = Intel 8051 (ALE, PSEN, AD)
decoder-parallel-preset-multibus = Multibus (XACK)
decoder-parallel-preset-hd44780 = Дисплей HD44780, напряму
decoder-parallel-preset-hd44780-backpack = Дисплей HD44780 через модуль PCF8574
decoder-parallel-option-rd-level = Активний рівень RD
decoder-parallel-option-wr-level = Активний рівень WR
decoder-parallel-option-iord-level = Активний рівень IORD
decoder-parallel-option-iowr-level = Активний рівень IOWR
decoder-parallel-option-psen-level = Активний рівень PSEN
decoder-parallel-option-e-level = Активний рівень E
decoder-parallel-option-ale-level = Активний рівень ALE
decoder-parallel-option-cs-level = Активний рівень CS
decoder-parallel-option-rd-edge = Фронт вибірки RD
decoder-parallel-option-wr-edge = Фронт вибірки WR
decoder-parallel-option-iord-edge = Фронт вибірки IORD
decoder-parallel-option-iowr-edge = Фронт вибірки IOWR
decoder-parallel-option-psen-edge = Фронт вибірки PSEN
decoder-parallel-option-e-edge = Фронт вибірки E
decoder-parallel-option-rw-read = Рівень R/W при читанні
decoder-parallel-option-io-m-io = Рівень IO/M для вводу-виводу
decoder-parallel-option-settle = Час встановлення без стробів (відліки)
decoder-parallel-choice-low = Низький
decoder-parallel-choice-high = Високий
decoder-parallel-choice-end = Кінець імпульсу
decoder-parallel-choice-start = Початок імпульсу
ann-parallel-write-max = З { $value }
ann-parallel-write-full = З { $second }
ann-parallel-write = З { $third }
ann-parallel-write-bare = З
ann-parallel-read-max = Ч { $value }
ann-parallel-read-full = Ч { $second }
ann-parallel-read = Ч { $third }
ann-parallel-read-bare = Ч
ann-parallel-cycle-max = { $value }
ann-parallel-cycle-full = { $second }
ann-parallel-cycle = { $third }
ann-parallel-cycle-bare = ?
ann-parallel-unstable = нестабільна: { $value }
ann-parallel-overlap = строби читання й запису разом
ann-pcf8574-write-full = 0x{ $value } · { $second }
ann-pcf8574-write = 0x{ $value }
ann-pcf8574-write-bare = { $value }
ann-pcf8574-read-long = читання 0x{ $value } · { $second }
ann-pcf8574-read = Ч { $value }
ann-pcf8574-nak-long = не підтверджено
ann-pcf8574-nak = NAK
# Контекстне меню доріжки і заголовок шини (специфікація 028).
lane-menu-make-bus = Створити шину
lane-menu-show-value = Показати як значення
lane-menu-show-lines = Показати лініями
lane-menu-fold = Згорнути
lane-menu-unfold = Розгорнути
lane-menu-rename-bus = Перейменувати
lane-menu-ungroup = Розгрупувати
bus-missing = { $count ->
    [one] бракує лінії: { $text }
    [few] бракує ліній: { $text }
   *[many] бракує ліній: { $text }
}
# Відмови правила назв шин із назвою каналу (специфікація 028).
refused-bus-repeat = Канал { $text } має той самий номер, що й інша лінія шини. Виберіть лінії з різними номерами. Нічого не змінено.
refused-bus-other-prefix = Назва каналу { $text } починається не так, як назви інших ліній. Виберіть лінії зі спільним префіксом назв, як-от D0–D7. Нічого не змінено.
refused-bus-no-number = Назва каналу { $text } не закінчується числом. Виберіть лінії з номером у назві, як-от D0–D7, або перейменуйте канал. Нічого не змінено.
refused-bus-in-bus = Канал { $text } уже є лінією шини. Виберіть інші лінії або спочатку розгрупуйте ту шину. Нічого не змінено.
refused-bus-too-wide = Лінії до каналу { $text } охоплюють понад 32 номери. Виберіть лінії, що охоплюють не більше 32 номерів. Нічого не змінено.
refused-bus-too-few = Шині потрібно щонайменше дві лінії, а поруч із каналом { $text } немає лінії з тим самим префіксом. Виділіть лінії, які треба згрупувати, або перейменуйте канали. Нічого не змінено.
channel-picker-group-buses = Шини
channel-picker-bus-lines = { $count ->
    [one] { FORMAT_NUMBER($count) } лінія
    [few] { FORMAT_NUMBER($count) } лінії
    [many] { FORMAT_NUMBER($count) } ліній
   *[other] { FORMAT_NUMBER($count) } лінії
}
notice-bus-lines-left-out = У шини більше ліній, ніж читає декодер; ці лінії не використано: { $text }.
