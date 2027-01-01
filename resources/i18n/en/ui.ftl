### status: draft
### Interface text of the application window: menus, toolbar, status line, dialogs and settings.
### Keys start with the area they belong to (`menu-`, `toolbar-`, `status-`, `dialog-`, `settings-`,
### `capture-`, `marker-`, `channel-`, `measure-`, `view-`, `end-reason-`).

### Application

# The window title and the product name. It stays the same in every language.
app-title = Logic Analyzer

### Status and capture results

# The application is doing nothing.
status-idle = Idle
# A capture is running.
status-capturing = Capturing
# A session file is being saved.
status-saving = Saving
# A session file is being opened.
status-loading = Loading
# Data of the capture is being deleted (a cut or a trim of the capture).
status-cropping = Deleting data
# The program is closing and keeps the tabs for the next start.
status-closing = Closing
# Memory in use over the memory limit; both values are already formatted sizes.
status-memory = { $used } / { $limit }
# The capture reached its configured length.
end-reason-completed = Capture completed
# The user stopped the capture.
end-reason-stopped = Stopped by you
# The capture stopped because it reached the memory limit.
end-reason-memory-limit = Memory limit reached
# The device was disconnected during the capture.
end-reason-disconnected = Device disconnected
# The device or its connection failed during the capture.
end-reason-device-error = Device error
# The capture finished but some samples were lost.
end-reason-samples-lost = Completed with lost samples
# The capture was loaded from a session file.
end-reason-loaded = Loaded from file
# The selected device disappeared; the argument is its identifier.
notice-device-removed = The selected device "{ $text }" is no longer available, so the default device was selected.

### Menus

# The File menu.
menu-file = File
# Start a new, empty capture.
menu-file-new = New capture
# File menu: close the tab that is shown.
menu-file-close-tab = Close tab
# Quit the application.
menu-file-quit = Quit
# The Capture menu.
menu-capture = Capture
# Start a capture.
menu-capture-start = Start
# Stop the running capture.
menu-capture-stop = Stop
menu-capture-restart-device = Restart the device
menu-capture-bootloader = Restart into bootloader
# Capture menu: keep the capture in a new tab (the >> button).
menu-capture-keep = Keep capture in a new tab

### Toolbar, view and dialogs

# Label of the device chooser.
toolbar-device = Device
# Label of the sample rate field (the value is in hertz).
toolbar-rate = Sample rate (Hz)
toolbar-rate-choice = Sample rate
# Label of the seed of the simulated signals.
toolbar-seed = Seed
# Placeholder of the seed field: a new seed is chosen at every start.
toolbar-seed-random = random
# Label of the choice of how busy the simulated signals are.
toolbar-profile = Signal
# Simulated signals with long quiet stretches.
profile-sparse = Sparse
# Simulated signals with moderate activity.
profile-normal = Normal
# Simulated signals with a transition every few samples.
profile-dense = Dense
# Button: start a capture.
toolbar-start = Start
# Button: stop the running capture.
toolbar-stop = Stop
# Label: the data on screen is simulated, not a measurement.
status-simulated = Simulated
# Label: samples were lost or the capture ended abnormally.
status-incomplete = Incomplete
# Label: there are changes that are not saved.
status-unsaved = Unsaved changes
# Shown in the signal view before the first capture.
view-no-capture = No capture yet. Choose a device and press Start.
# Shown in the signal view when the capture has no samples.
view-empty = The capture has no samples.
# Shown in the signal view when the signals could not be drawn.
view-cannot-draw = The signals cannot be drawn.
# The default name of a channel; the argument is its number, counted from 0.
channel-default = Channel { $number }
# The short mark of the lane of a virtual channel that is too low for its identifier under the name.
lane-virtual = virt
# Title of the question about a capture that is not saved.
dialog-unsaved-title = Unsaved capture
# Question about a capture that is not saved.
dialog-unsaved-body = The capture has not been saved. What do you want to do with it?
# Button: save the capture first.
dialog-save = Save
# Button: throw the unsaved capture away.
dialog-discard = Discard
# Button: do not carry on.
dialog-cancel = Cancel

### View and channels

# The View menu.
menu-view = View
# Show less time in the view.
menu-view-zoom-in = Zoom in
# Show more time in the view.
menu-view-zoom-out = Zoom out
# Show the whole capture.
menu-view-fit = Fit all
# Move the view to the start of the capture.
menu-view-start = Go to start
# Move the view to the end of the capture.
menu-view-end = Go to end
# Move the view a little towards the start.
menu-view-pan-left = Pan left
# Move the view a little towards the end.
menu-view-pan-right = Pan right
# Move the view by one whole window towards the start.
menu-view-page-left = Page left
# Move the view by one whole window towards the end.
menu-view-page-right = Page right
# Keep the view at the newest data of a running capture.
menu-capture-follow = Follow latest data
# Button: restore the default names, colours, order and visibility.
channel-reset = Reset

### Messages

# Button: remove the message.
notice-dismiss = Dismiss
# Button: remove every message.
notice-dismiss-all = Dismiss all
# Button: open the folder with the log files, for a bug report.
notice-log = Show log location
# Button: show the recent messages.
notice-list = Messages
# The Help menu.
menu-help = Help
# Open the folder with the log files.
menu-help-log = Show log location

### Markers and measurements

# The Markers menu.
menu-markers = Markers
# Start placing a single marker: the next click on the signals fixes it.
menu-markers-place-single = Place single marker
# Start placing a pair marker: two clicks on the signals fix its two ends.
menu-markers-place-pair = Place pair marker
# Stop placing a marker; nothing is added.
menu-markers-cancel = Cancel placement
# Go to the previous marker.
menu-markers-previous = Previous marker
# Go to the next marker.
menu-markers-next = Next marker
# Remove the selected marker.
menu-markers-remove = Remove marker
# Remove every marker.
menu-markers-remove-all = Remove all markers
# Turn snapping of markers to signal transitions on or off.
menu-markers-snap = Snap to transitions
# Title of the panel that lists the markers.
panel-markers = Markers
# Button that starts placing a single marker (a point in time).
marker-single-add = Single marker
# Button that starts placing a pair marker (an interval with a start and an end).
marker-pair-add = Pair marker
# Shown in the Markers view when there is no marker.
marker-empty = No markers. Use the buttons above to add one.
# Status line while a single marker is being placed.
marker-placing-single = Click to place the marker. Esc cancels.
# Status line while the first end of a pair marker is being placed.
marker-placing-pair-first = Click to place the first end of the pair. Esc cancels.
# Status line while the second end of a pair marker is being placed.
marker-placing-pair-second = Click to place the second end. Esc cancels.
# Status line while the view has zoomed in by itself so that an edge can be found.
marker-zoomed-in = Zoomed in to find the edge. The view returns when you click or press Esc.
# Shown in the Markers view when no more markers can be added.
marker-limit = The limit of 64 markers is reached. Delete one to add another.
# Tooltip of the button that opens the actions of a marker.
# Button that deletes a marker.
marker-delete = Delete
# Placeholder of the field for the comment of a marker.
marker-comment = Comment
# Action of a single marker: it and the single marker that is clicked next become a pair.
marker-make-pair = Make a pair
# Shown while a pair is being made: the first single marker is chosen.
marker-join-hint = Click the second single marker. Esc cancels.
# Action of a single marker: time is counted from it.
marker-action-origin = Count time from here
# Action of the single marker that time is counted from: count from the start again.
marker-action-origin-reset = Time counts from the start
# Action of a single marker: delete the data to its left.
marker-action-cut-left = Delete data to the left
# Action of a single marker: delete the data to its right.
marker-action-cut-right = Delete data to the right
# Action of a single marker: scroll the view to it.
marker-action-scroll = Scroll to it
# Action of a pair marker: keep only the data between its ends.
marker-action-trim = Trim to the pair
# Action of a pair marker: zoom and scroll so that the pair fills the view.
marker-action-fit = Fit the view to the pair
# Action of a pair marker: replace it by two single markers.
marker-action-split = Convert to two single markers
# Why an action that deletes data is not available: a capture is running.
marker-cut-disabled-running = Not possible while a capture is running
# Why an action that deletes data is not available: there is nothing to delete.
marker-cut-disabled-nothing = There is nothing to delete on that side
# Notice: pairs that would have been left with one end were removed; the text is how many.
marker-cut-pair-removed = Pairs left with only one end were removed: { $text }.
# Title of the question before data of the capture is deleted.
dialog-crop-title = Delete data?
# Question: the data to the left of a single marker is deleted; lost and kept are durations.
dialog-crop-left-body = The data to the left of the marker will be deleted: { $lost } ({ $percent }%). { $kept } will remain. This cannot be undone.
# Question: the data to the right of a single marker is deleted.
dialog-crop-right-body = The data to the right of the marker will be deleted: { $lost } ({ $percent }%). { $kept } will remain. This cannot be undone.
# Question: only the data between the ends of a pair marker is kept.
dialog-crop-pair-body = Only the data between the ends of the pair will be kept: { $kept }. { $lost } ({ $percent }%) will be deleted. This cannot be undone.
# Button that confirms the deletion of data.
dialog-crop-confirm = Delete
# Title of the progress dialog while data of the capture is being deleted.
dialog-cropping = Deleting data
# Names of the eight colours of a marker, for the tooltips of the swatches.
marker-colour-0 = Red
marker-colour-1 = Amber
marker-colour-2 = Green
marker-colour-3 = Teal
marker-colour-4 = Blue
marker-colour-5 = Violet
marker-colour-6 = Pink
marker-colour-7 = Grey
panel-capture = Capture
panel-view-capture = Capture settings
panel-view-decoders = Decoders
panel-view-markers = Markers and measuring
capture-length-seconds = Length (seconds)
capture-length-samples = Samples: { $count }
capture-length-invalid = Enter the length as a number of seconds, such as 2.5.
capture-length-decimals = Use at most nine digits after the point.
capture-length-small = That is less than one sample at this sample rate.
capture-length-large = That is longer than a capture can be.
capture-length-no-rate = Set the sample rate first.
# The trigger of a capture (shown for a device that has one).
trigger-type = Trigger
trigger-none = No trigger
trigger-level-low = Level: low
trigger-level-high = Level: high
trigger-rising = Rising edge
trigger-falling = Falling edge
trigger-any = Any edge
trigger-pattern = Pattern
trigger-fast-pattern = Fast pattern
trigger-channel = Trigger channel (first channel of a pattern)
trigger-pattern-levels = Pattern levels, first channel first (0 or 1)
capture-pre-trigger = Samples before the trigger
capture-after-trigger = Samples after the trigger: { $count }
capture-bursts = Bursts (0 for one capture)
# Chains of boards that capture together (shown when a board that can be chained is connected).
chain-title = Chains of boards
chain-help = Boards wired together capture as one device. Choose the boards in order; the first is the master.
chain-name = Name of the chain
chain-create = Create the chain
chain-remove = Remove
chain-shift = Shift
chain-master = Master
chain-slave = Slave
chain-no-boards = No board that can be chained is free.
chain-board-missing = (not connected)
capture-channels = Channels to record
capture-channels-all = All
capture-channels-none = None
capture-no-channel = No channel is chosen: choose at least one to start.

### Session files

# Open a saved session file.
menu-file-open = Open…
# Save the capture to its session file.
menu-file-save = Save
# Save the capture to a new session file.
menu-file-save-as = Save as…
# Heading of the list of recently used session files in the File menu.
menu-file-recent = Recent files
menu-file-recent-empty = No recent files
menu-file-recent-missing = (missing)
menu-file-recent-remove-missing = Remove unavailable entries
menu-file-recent-clear = Clear the list
# Shown while a session file is being written.
dialog-saving = Saving the session…
# Shown while a session file is being read.
dialog-opening = Opening the session…
# Title of the file chooser that opens a session.
dialog-open-title = Open a session
# Title of the file chooser that saves a session.
dialog-save-title = Save the session
# Name of the file type filter for session files (.lasession).
dialog-filter-session = Logic analyzer sessions
# The window title of a capture that has no file yet.
title-untitled = Untitled capture
# Information: the file stores view settings written by a newer version.
notice-view-newer = The view settings in this file come from a newer version and were not applied. They stay in the file as they are.

### Settings and About

# Open the settings dialog.
menu-file-settings = Settings…
# Make the whole interface larger.
menu-view-scale-up = Larger interface
# View menu: show the next tab.
menu-view-next-tab = Next tab
# View menu: show the previous tab.
menu-view-previous-tab = Previous tab
# Make the whole interface smaller.
menu-view-scale-down = Smaller interface
# Show or hide dots at the places where the signals were measured.
menu-view-sample-marks = Show sample marks
# Open the about dialog.
menu-help-about = About
# Title of the settings dialog.
settings-title = Settings
settings-unsaved-title = Unsaved capture
settings-remember-choice = Remember my choice
# Label of the language choice.
settings-language = Language
# Label of the colour theme choice.
settings-theme = Theme
# Theme choice: follow the operating system.
theme-system = Follow the system
# Theme choice: light colours.
theme-light = Light
# Theme choice: dark colours.
theme-dark = Dark
# Theme choice: maximum contrast.
theme-high-contrast = High contrast
# Label of the interface scale choice (a percentage follows).
settings-scale = Interface scale
# Label of the memory limit of one capture.
settings-memory = Memory limit of a capture
# The unit after the memory limit field (mebibytes).
settings-memory-unit = MiB
# Note under the memory limit: when it takes effect.
settings-memory-note = Applies to the next capture.
# Validation message of the memory limit; the arguments are the smallest and the largest value in MiB.
settings-memory-invalid = Enter a whole number of MiB from { $min } to { $max }.
# Button: close a dialog.
dialog-close = Close
# Title of the about dialog.
about-title = About
# Text of the about dialog; the argument is the version number.
about-body = Logic Analyzer { $version }. Records digital signals and shows them on a timeline; a simulated device lets you try it without hardware.
# License line of the about dialog.
about-license = Free software under the GNU General Public License, version 3.

### Decoders: the sample decoder
# The sample decoder (decoders describe themselves with these keys).
decoder-sample-clocked-bits-name = Clocked bits
decoder-sample-clocked-bits-description = Reads bits from a data line on the edges of a clock line and groups them into bytes. A sample decoder that shows what decoders can do.
decoder-sample-clocked-bits-signal-clock = Clock
decoder-sample-clocked-bits-signal-data = Data
decoder-sample-clocked-bits-option-clock_edge = Clock edge
decoder-sample-clocked-bits-choice-clock_edge-rising = Rising
decoder-sample-clocked-bits-choice-clock_edge-falling = Falling
decoder-sample-clocked-bits-option-bit_order = Bit order
decoder-sample-clocked-bits-choice-bit_order-msb = Most significant bit first
decoder-sample-clocked-bits-choice-bit_order-lsb = Least significant bit first
decoder-sample-clocked-bits-option-bits = Bits per byte
decoder-sample-clocked-bits-option-idle = Idle limit (samples)
# Annotation: a byte. $value is the value in hexadecimal, such as 0x5A.
ann-sample-clocked-bits-byte = Byte { $value }
# Annotation: one sampled bit. $value is 0 or 1.
ann-sample-clocked-bits-bit = Bit { $value }
# Annotation (error): a byte that ended early. $value is the number of bits it had.
ann-sample-clocked-bits-incomplete = Incomplete byte: { $value } bits
# Annotation (error): positions of the capture were lost here.
ann-sample-clocked-bits-gap = Samples lost here

### Decoders: I2C
# The I2C decoder (decoders describe themselves with these keys).
decoder-i2c-name = I2C
decoder-i2c-description = Reads the I2C bus (two wires, clock and data): the address, the bytes and the acknowledgements of every transaction.
decoder-i2c-signal-scl = Clock (SCL)
decoder-i2c-signal-sda = Data (SDA)
decoder-i2c-option-address = Address notation
decoder-i2c-choice-address-addr7 = 7-bit address (without the direction bit)
decoder-i2c-choice-address-addr8 = 8-bit value (with the direction bit)
decoder-i2c-option-radix = Number base
decoder-i2c-choice-radix-hex = Hexadecimal
decoder-i2c-choice-radix-dec = Decimal
decoder-i2c-choice-radix-bin = Binary
# Annotation: a start condition (the data line falls while the clock is high).
ann-i2c-start = Start
# Annotation: a repeated start condition (a start without a stop before it).
ann-i2c-repeated-start = Repeated start
# Annotation: a stop condition (the data line rises while the clock is high).
ann-i2c-stop = Stop
# Annotation: a whole transaction that writes. $value is the address of the target, such as 0x50.
ann-i2c-transaction-write = Write to { $value }
# Annotation: a whole transaction that reads. $value is the address of the target, such as 0x50.
ann-i2c-transaction-read = Read from { $value }
ann-i2c-transaction-write-long = Write to { $value }: { $second }
ann-i2c-transaction-read-long = Read from { $value }: { $second }
# Annotation: the address byte of a write. $value is the address, such as 0x50.
ann-i2c-address-write = Address { $value } (write)
# Annotation: the address byte of a read. $value is the address, such as 0x50.
ann-i2c-address-read = Address { $value } (read)
# Annotation: a data byte. $value is its value, such as 0x12.
ann-i2c-data = Data { $value }
# Annotation: the receiver acknowledged the byte.
ann-i2c-ack = ACK
# Annotation: the receiver did not acknowledge the byte.
ann-i2c-nak = NAK
# Annotation: a transaction that was not finished (the capture ended or samples were lost).
ann-i2c-incomplete = Incomplete transaction
# Annotation (error): a byte that ended early. $value is the number of bits that were read.
ann-i2c-error-byte-cut = Byte cut short after { $value } bits
# Annotation (error): the address was not acknowledged. $value is the address, such as 0x50.
ann-i2c-error-address-nak = Address { $value } not acknowledged
# Annotation (error): a byte written to a target was not acknowledged. $value is the byte, such as 0x12.
ann-i2c-error-data-nak = Data { $value } not acknowledged
# Annotation (error): a start condition followed by a stop condition with no clock pulse between them.
ann-i2c-error-empty = Empty transaction: no address
# Annotation (error): positions of the capture were lost here.
ann-i2c-error-gap = Samples lost here

decoder-spi-name = SPI
decoder-spi-description = Reads the SPI bus (clock, enable and one or two data lines): the frames and the words of every transfer, with the value on each data line.
decoder-spi-signal-mosi = Data out (MOSI, optional)
decoder-spi-signal-miso = Data in (MISO, optional)
decoder-spi-signal-clk = Clock (SCLK)
decoder-spi-signal-enable = Enable (chip select, optional)
decoder-spi-option-order = Bit order
decoder-spi-option-bits = Bits per word (1 to 64)
decoder-spi-option-cpol = Clock polarity (CPOL)
decoder-spi-option-cpha = Clock phase (CPHA)
decoder-spi-option-enable-active = Enable line
decoder-spi-choice-order-msb = Most significant bit first
decoder-spi-choice-order-lsb = Least significant bit first
decoder-spi-choice-cpol-0 = CPOL = 0: the clock idles low
decoder-spi-choice-cpol-1 = CPOL = 1: the clock idles high
decoder-spi-choice-cpha-0 = CPHA = 0: data is read at the first clock edge
decoder-spi-choice-cpha-1 = CPHA = 1: data is read at the second clock edge
decoder-spi-choice-enable-active-low = Active low
decoder-spi-choice-enable-active-high = Active high
# Annotation: a word read on the MOSI line, in its longest form. $value is the value with its 0x, such as 0x9F;
# the shorter forms of the same block (the key without -full, and with -bare) are used when this one does not fit.
ann-spi-word-mosi-full = MOSI: { $value }
# The same, without the name of the line.
ann-spi-word-mosi = { $value }
# The same, without the 0x: $second is the digits alone, such as 9F.
ann-spi-word-mosi-bare = { $second }
# Annotation: a word read on the MISO line, in its longest form.
ann-spi-word-miso-full = MISO: { $value }
# The same, without the name of the line.
ann-spi-word-miso = { $value }
# The same, without the 0x.
ann-spi-word-miso-bare = { $second }
# Annotation (error): a word cut short by the end of the frame. $second is the bits read and the bits of a word, such as 4/8; $value is what was read.
ann-spi-word-incomplete = Incomplete word: { $second } bits ({ $value })
# Annotation (error): the clock was not at its idle level (low) when the frame began.
ann-spi-error-clock-not-idle-low = The clock was not low (its idle level) when the frame began
# Annotation (error): the clock was not at its idle level (high) when the frame began.
ann-spi-error-clock-not-idle-high = The clock was not high (its idle level) when the frame began
# Annotation (error): positions of the capture were lost here.
ann-spi-error-gap = Samples lost here
# Overlay on the enable line: a frame begins.
ann-spi-enable-start = Frame start
# Overlay on the enable line: a frame ends.
ann-spi-enable-end = Frame end
# Overlay on the clock: the edge at which the data lines are read.
ann-spi-clock-sample = Bit read

decoder-uart-name = UART
decoder-uart-description = Reads a serial line (one wire, no clock): the frames of start bit, data, parity and stop bits at the baud rate you give, with the byte of each.
decoder-uart-signal-line = Line
decoder-uart-option-baud = Baud rate
decoder-uart-option-data-bits = Data bits (5 to 9)
decoder-uart-option-parity = Parity
decoder-uart-option-stop-bits = Stop bits
decoder-uart-option-order = Bit order
decoder-uart-option-invert = Signal inverted
decoder-uart-option-mode = Mode
decoder-uart-choice-parity-none = None
decoder-uart-choice-parity-even = Even
decoder-uart-choice-parity-odd = Odd
decoder-uart-choice-parity-mark = Mark (always 1)
decoder-uart-choice-parity-space = Space (always 0)
decoder-uart-choice-stop-1 = 1 stop bit
decoder-uart-choice-stop-1-5 = 1.5 stop bits
decoder-uart-choice-stop-2 = 2 stop bits
decoder-uart-choice-order-lsb = Least significant bit first
decoder-uart-choice-order-msb = Most significant bit first
decoder-uart-choice-mode-normal = Normal
decoder-uart-choice-mode-address-msb0 = Address when the most significant bit is 0
decoder-uart-choice-mode-address-msb1 = Address when the most significant bit is 1
# Annotation: a frame (byte) whose value is a printable character, longest form: $value is the value with its 0x, such as 0x48; $third the quoted character, 'H'. The shorter forms of the same block are the key without -full and the key with -bare ($second, the digits alone) and are used when this one does not fit.
ann-uart-char-full = { $value } { $third }
ann-uart-char = { $value }
ann-uart-char-bare = { $second }
# Annotation: a frame (byte) that has no printable character, longest form: $value with its 0x; shorter forms as for the character.
ann-uart-byte-full = { $value }
ann-uart-byte = { $value }
ann-uart-byte-bare = { $second }
# Annotation: an address frame of a link that marks addresses, longest form: $value is the address with its 0x; the high bit that marks it is not part of it.
ann-uart-address-full = Address { $value }
ann-uart-address = { $value }
ann-uart-address-bare = { $second }
# Annotation: a data frame of a link that marks addresses, longest form.
ann-uart-data-full = Data { $value }
ann-uart-data = { $value }
ann-uart-data-bare = { $second }
# Annotation (error): the line was held at the start level for a whole frame or more.
ann-uart-break = Break
# Annotation: a frame that the capture ended inside, or that lost samples.
ann-uart-incomplete = Incomplete frame
# Annotation (error): the parity bit did not match the data.
ann-uart-error-parity = Parity error
# Annotation (error): the stop bit was not at the stop level, usually a wrong baud rate or setup.
ann-uart-error-framing = Framing error
# Annotation (error): the baud rate leaves fewer than three samples to a bit at the sample rate of the capture, so nothing is read.
ann-uart-error-baud-too-high = The baud rate is too high for the sample rate of the capture
# Annotation (error): positions of the capture were lost here.
ann-uart-error-gap = Samples lost here
# Overlay on the line: a frame begins (the edge of the start bit).
ann-uart-start = Start
# Overlay on the line: the instant at which a bit is read, the middle of the bit.
ann-uart-bit-read = Bit read
decoder-modbus-name = Modbus RTU
decoder-modbus-description = Reads the results of one or two UART decoders: the line of the master (requests) and the line of the slave (answers). It cuts the bytes into messages at the silences of the protocol, checks the CRC, pairs requests with answers and reads the data of the common functions.
decoder-modbus-input-tx = Master line (TX decoder)
decoder-modbus-input-rx = Slave line (RX decoder)
decoder-modbus-option-silence-us = Silence between messages (µs, 0 = automatic)
decoder-modbus-option-check = Verify the check value
decoder-modbus-option-registers = Register display
decoder-modbus-choice-registers-hex = Hexadecimal
decoder-modbus-choice-registers-dec = Decimal
ann-modbus-req-3-full = { $value }: Read Holding Registers, { $third } from { $second }
ann-modbus-req-3 = Read Holding Registers
ann-modbus-req-3-bare = { $value } · F03
ann-modbus-rsp-3-full = { $value }: { $second } registers: { $third }
ann-modbus-rsp-3 = Read Holding Registers
ann-modbus-rsp-3-bare = { $value } · F03
ann-modbus-req-1-full = { $value }: Read Coils, { $third } from { $second }
ann-modbus-req-1 = Read Coils
ann-modbus-req-1-bare = { $value } · F01
ann-modbus-req-2-full = { $value }: Read Discrete Inputs, { $third } from { $second }
ann-modbus-req-2 = Read Discrete Inputs
ann-modbus-req-2-bare = { $value } · F02
ann-modbus-req-4-full = { $value }: Read Input Registers, { $third } from { $second }
ann-modbus-req-4 = Read Input Registers
ann-modbus-req-4-bare = { $value } · F04
ann-modbus-req-5-full = { $value }: Write Single Coil { $second } = { $third }
ann-modbus-req-5 = Write Single Coil
ann-modbus-req-5-bare = { $value } · F05
ann-modbus-req-6-full = { $value }: Write Single Register { $second } = { $third }
ann-modbus-req-6 = Write Single Register
ann-modbus-req-6-bare = { $value } · F06
ann-modbus-req-15-full = { $value }: Write Multiple Coils, { $third } from { $second }
ann-modbus-req-15 = Write Multiple Coils
ann-modbus-req-15-bare = { $value } · F15
ann-modbus-req-16-full = { $value }: Write Multiple Registers, { $third } from { $second }
ann-modbus-req-16 = Write Multiple Registers
ann-modbus-req-16-bare = { $value } · F16
ann-modbus-req-22-full = { $value }: Mask Write Register { $second }, masks { $third }
ann-modbus-req-22 = Mask Write Register
ann-modbus-req-22-bare = { $value } · F22
ann-modbus-req-23-full = { $value }: Read/Write Multiple Registers: read { $second }, write { $third }
ann-modbus-req-23 = Read/Write Multiple Registers
ann-modbus-req-23-bare = { $value } · F23
ann-modbus-req-43-full = { $value }: Read Device Identification, category { $second }, from object { $third }
ann-modbus-req-43 = Read Device Identification
ann-modbus-req-43-bare = { $value } · F43
ann-modbus-rsp-1-full = { $value }: { $second } bytes (coils): { $third }
ann-modbus-rsp-1 = Read Coils
ann-modbus-rsp-1-bare = { $value } · F01
ann-modbus-rsp-2-full = { $value }: { $second } bytes (inputs): { $third }
ann-modbus-rsp-2 = Read Discrete Inputs
ann-modbus-rsp-2-bare = { $value } · F02
ann-modbus-rsp-4-full = { $value }: { $second } registers: { $third }
ann-modbus-rsp-4 = Read Input Registers
ann-modbus-rsp-4-bare = { $value } · F04
ann-modbus-rsp-5-full = { $value }: Write Single Coil { $second }: { $third }
ann-modbus-rsp-5 = Write Single Coil
ann-modbus-rsp-5-bare = { $value } · F05
ann-modbus-rsp-6-full = { $value }: Write Single Register { $second }: { $third }
ann-modbus-rsp-6 = Write Single Register
ann-modbus-rsp-6-bare = { $value } · F06
ann-modbus-rsp-15-full = { $value }: Write Multiple Coils from { $second }: { $third }
ann-modbus-rsp-15 = Write Multiple Coils
ann-modbus-rsp-15-bare = { $value } · F15
ann-modbus-rsp-16-full = { $value }: Write Multiple Registers from { $second }: { $third }
ann-modbus-rsp-16 = Write Multiple Registers
ann-modbus-rsp-16-bare = { $value } · F16
ann-modbus-rsp-22-full = { $value }: Mask Write Register { $second }: { $third }
ann-modbus-rsp-22 = Mask Write Register
ann-modbus-rsp-22-bare = { $value } · F22
ann-modbus-rsp-23-full = { $value }: { $second } registers: { $third }
ann-modbus-rsp-23 = Read/Write Multiple Registers
ann-modbus-rsp-23-bare = { $value } · F23
ann-modbus-rsp-43-full = { $value }: Read Device Identification: { $second } objects, conformity level { $third }
ann-modbus-rsp-43 = Read Device Identification
ann-modbus-rsp-43-bare = { $value } · F43
ann-modbus-fn-other-full = { $value }: Function { $second }, { $third } bytes
ann-modbus-fn-other = Function { $second }
ann-modbus-fn-other-bare = { $value } · { $second }
ann-modbus-exception-1-full = { $value }: Function { $second } failed: Illegal Function
ann-modbus-exception-1 = Illegal Function
ann-modbus-exception-1-bare = { $value } · { $third }
ann-modbus-exception-2-full = { $value }: Function { $second } failed: Illegal Data Address
ann-modbus-exception-2 = Illegal Data Address
ann-modbus-exception-2-bare = { $value } · { $third }
ann-modbus-exception-3-full = { $value }: Function { $second } failed: Illegal Data Value
ann-modbus-exception-3 = Illegal Data Value
ann-modbus-exception-3-bare = { $value } · { $third }
ann-modbus-exception-4-full = { $value }: Function { $second } failed: Server Device Failure
ann-modbus-exception-4 = Server Device Failure
ann-modbus-exception-4-bare = { $value } · { $third }
ann-modbus-exception-5-full = { $value }: Function { $second } failed: Acknowledge
ann-modbus-exception-5 = Acknowledge
ann-modbus-exception-5-bare = { $value } · { $third }
ann-modbus-exception-6-full = { $value }: Function { $second } failed: Server Device Busy
ann-modbus-exception-6 = Server Device Busy
ann-modbus-exception-6-bare = { $value } · { $third }
ann-modbus-exception-8-full = { $value }: Function { $second } failed: Memory Parity Error
ann-modbus-exception-8 = Memory Parity Error
ann-modbus-exception-8-bare = { $value } · { $third }
ann-modbus-exception-10-full = { $value }: Function { $second } failed: Gateway Path Unavailable
ann-modbus-exception-10 = Gateway Path Unavailable
ann-modbus-exception-10-bare = { $value } · { $third }
ann-modbus-exception-11-full = { $value }: Function { $second } failed: Gateway Target Failed to Respond
ann-modbus-exception-11 = Gateway Target Failed to Respond
ann-modbus-exception-11-bare = { $value } · { $third }
ann-modbus-exception-other-full = { $value }: Function { $second } failed: Exception { $third }
ann-modbus-exception-other = Exception { $third }
ann-modbus-exception-other-bare = { $value } · { $third }
ann-modbus-short-full = { $value } bytes: too short
ann-modbus-short = Too short
ann-modbus-short-bare = { $value }
ann-modbus-long = More than 256 bytes
ann-modbus-incomplete = Incomplete message
ann-modbus-error-crc = Check value { $value }, expected { $second }
ann-modbus-error-line = Byte damaged on the line
ann-modbus-error-mismatch = The response does not fit the request
ann-modbus-error-no-answer = No answer
ann-modbus-error-not-bytes = The frame is not 8 bits wide
ann-modbus-error-bad-layout = The data does not fit the function

### Decoders: menu, panel and the selected annotation
menu-decoders = Decoders
menu-decoders-add = Add decoder
menu-decoders-previous = Previous annotation
menu-decoders-next = Next annotation
menu-decoders-goto = Go to selected annotation
panel-decoders = Decoders
decoders-add = Add decoder
decoders-empty = No decoders yet. Add one to see what the signals say.
decoders-need-capture = Capture or open signals first.
decoder-state-waiting = Waiting
decoder-state-running = Running
decoder-state-finished = Finished
decoder-state-cancelled = Cancelled
decoder-state-failed = Failed
decoder-needs-channels = Choose the channels to start decoding.
decoder-needs-inputs = Choose the decoders to read from to start decoding.
decoder-input-none = — none —
decoder-channel-none = (none)
decoder-channel-unavailable = { $name } (not recorded)
decoder-channel-group-constants = Constants
decoder-channel-group-physical = Channels
decoder-channel-group-instance = { $name } · { $prefix }
channel-picker-unassigned = not assigned
channel-picker-filter = Type to filter
channel-picker-pick = Pick a lane in the signal view (Escape cancels)
decoder-bus-remove-line = Remove the last line
decoder-bus-fill-following = Fill with the following channels
decoder-bus-fill-names = Fill by names
channel-picker-no-match = No channel matches
channel-picker-used-by = used by { $name }
channel-picker-recognised = found by name
decoder-channels-unrecorded = A channel of this decoder is not recorded, so the decoder does not run.
decoder-annotations = Annotations: { $number }
decoder-incomplete = Incomplete results

### Decoders: the simulation of signals that are valid for a decoder
decoder-generator-errors = Plant deliberate errors in the simulated signals
decoder-generator-rate = About one byte in this many is cut short

### Decoders: running, cancelling and the memory limit
decoder-cancel = Cancel
# The button in the header of a decoder that opens the list of the channels it publishes.
settings-decoder-memory = Memory limit of decoder results
settings-decoder-memory-note = Shared by all decoders. Applies to the next pass.

### Decoders: stacking
decoder-source = Reads from
decoder-source-capture = The capture
dialog-remove-decoder-title = Remove decoder
dialog-remove-decoder-body = Other decoders read from this one. Removing it removes them too. The capture is not affected.
dialog-remove-decoder-confirm = Remove them all

### Decoders: saving and opening
notice-decoders-newer = This file has decoders from a newer version of the application. They are kept as they are and not shown; the capture opens normally.
notice-layout-newer = This file holds signal heights saved by a newer version of the application. They are kept as they are and not shown; the capture opens with automatic heights.
notice-virtual-lanes-newer = The virtual channels shown in this file come from a newer version and were not shown. They stay in the file as they are.
notice-virtual-lanes-dropped = Shown virtual channels whose decoder or channel is not in this file: { $text }. They are not shown.
notice-buses-newer = The buses in this file come from a newer version and were not shown. They stay in the file as they are.
notice-buses-changed = Buses that could not be restored as saved: { $text }. Their missing lines were dropped, and a bus whose channel names no longer form it, or that has fewer than two lines left, was ungrouped.
notice-buses-decoder-removed = The removed decoder took its channels out of these buses: { $text }. A bus left with fewer than two lines was ungrouped.
notice-source-removed = { $text } was removed: the decoders that read its channels have those roles empty now. Choose other channels for them.
notice-outputs-removed = A formula that other decoders read is gone, so they lost that channel: { $text }. Choose other channels for them.
notice-channel-names-cleared = Some channel names of this file are no longer allowed (a name used twice, or one with a dot), so these channels show their default labels: { $text }. Rename them if you want.
notice-results-outdated = The saved results of these decoders were made by an earlier version of them, so they are being decoded again: { $text }.
settings-save-decoder-results = Save decoded results with the session
settings-save-decoder-results-note = Makes the file larger. Without it the decoders run again when the file is opened.

### Tabs
# Label of the first tab, which receives every new capture.
tabs-capture = Capture
# Tooltip of a tab whose capture has no file: the sample rate and the length.
tabs-unsaved-capture = { $rate }, { $length }
# Label of a kept tab whose capture has no file; the number stays with the tab.
tabs-untitled = Untitled { $number }
# Tooltip of the >> button: keep the capture in a tab of its own.
tabs-keep = Keep this capture in its own tab
# Tab menu: close the tab.
tabs-close = Close
# Tab menu: empty the Capture tab.
tabs-clear = Clear
# Tab menu: a submenu that copies settings to another tab.
tabs-copy = Copy to
# Copy submenu: the decoders replace those of the other tab.
tabs-copy-decoders = Decoders
# Copy submenu: the names, colours, heights and order of the channels.
tabs-copy-channels = Channel settings
# Copy submenu: decoders and channel settings.
tabs-copy-all = All settings
# Tooltip of the tabs while they cannot be switched.
tabs-locked = Tabs cannot be switched while a capture or a file operation runs
# Notice: a tab of the previous run could not be restored; the text is its label.
notice-tab-restore-failed = A tab of the previous run could not be restored and is shown empty: { $text }
# Title of the question before an unsaved tab is closed.
dialog-close-tab-title = Close the tab?
# Question before an unsaved tab is closed; the text is its label.
dialog-close-tab-body = The tab "{ $text }" has not been saved. What do you want to do with it?
# Title of the question when tabs could not be kept for the next start.
dialog-close-failed-title = Tabs could not be kept
# Question when tabs could not be kept for the next start; the text lists their labels.
dialog-close-failed-body = These tabs could not be kept for the next start: { $text }. Save them to files, close anyway and lose them, or go back.
# Button: close the program and lose the tabs that could not be kept.
dialog-close-anyway = Close anyway
# Title of the question before a file open in another tab is replaced.
dialog-overwrite-open-title = Replace the open file?
# Question before a file open in another tab is replaced; the text is the file name.
dialog-overwrite-open-body = The file "{ $text }" is open in another tab. Saving here replaces it; that tab keeps showing its own data.
# Button: replace the file.
dialog-overwrite-open-confirm = Replace

# Notice: arguments of the command line that are not file names and were not understood; the text lists them.
notice-unknown-option = These command-line options are not known and were ignored: { $text }. Files named on the command line are still opened.
# Status line: files given from outside wait until the running capture or file operation ends.
status-files-waiting = { $count ->
    [one] 1 file waiting
   *[other] { FORMAT_NUMBER($count) } files waiting
}
# Message box of a second start: the program is already running but does not take the files.
instance-unreachable-title = Logic Analyzer is already running
# Body of that message box.
instance-unreachable-body = Logic Analyzer is already running but does not answer, so the file could not be opened in it. Switch to its window, or close it (or end it in the task manager) and try again.
decoder-pcf8574-name = I2C port expander
decoder-pcf8574-description = Reads the results of an I2C decoder and follows the eight pins P0 to P7 of a PCF8574 or PCF8574A: each byte written to the chip sets them, each byte read shows them. The pins are virtual channels that other decoders can read.
decoder-pcf8574-chip = Chip
decoder-pcf8574-chip-pcf8574 = PCF8574 (0x20–0x27)
decoder-pcf8574-chip-pcf8574a = PCF8574A (0x38–0x3F)
decoder-pcf8574-address = Address pins A2 A1 A0
decoder-parallel-name = Parallel bus
decoder-parallel-description = Reads a parallel bus (data and address lines, read and write strobes, chip select and control lines): one cycle at each sampling edge of a strobe, with its direction, address and data. A preset sets the levels and edges of a known bus and finds its lines by their names.
decoder-logic-name = Logic expressions
decoder-logic-description = Computes channels from channels with formulas in a subset of VHDL (and, or, xor, not, slices, comparisons, when … else). Each output is a channel that can be shown as a lane and read by other decoders; the inputs are found by their names.
decoder-logic-option-formulas = Formulas
logic-apply = Apply
logic-inputs = Inputs
logic-not-applied = Changes not applied
logic-input-name = New input name
logic-input-add = Add input
logic-input-name-invalid = Not a name the formulas can use: a Latin letter, then letters, digits and single underscores, at most 16 characters, and not a reserved word.
logic-input-name-taken = Another input or an output has this name.
logic-input-rename = Rename to…
logic-input-remove = Remove the input
logic-input-to-choose = To be chosen: nothing is computed until every line has a channel.
logic-error-syntax = Expected { $expected ->
    [value] a value
    [name] a name
    [number] a number
    [bit] '0' or '1'
    [assign] “<=”
    [semicolon] “;”
    [close] “)”
    [else] “else”
    [downto] “downto”
    [quote] “"”
   *[formula] a formula
}, found { $at ->
    [end] the end of the text
    [line-end] the end of the line
   *[token] “{ $found }”
}.
logic-error-mixed = “{ $first }” and “{ $second }” need parentheses to show which comes first.
logic-error-chain = “{ $operator }” cannot be chained: add parentheses.
logic-error-reserved = “{ $name }” is a reserved word and cannot be a name.
logic-error-name = “{ $name }” is not a valid name: a Latin letter, then letters, digits and single underscores, at most 16 characters.
logic-error-bits = { $text } is not a valid bit string: 1 to 32 bits of 0 and 1, or hexadecimal digits after x.
logic-error-downto = Write the indices from high to low with “downto”.
logic-error-index = { $name }({ $index }) is beyond the input, which has { $width } lines.
logic-error-width = The sides have { $left } and { $right } bits: compare values of the same width.
logic-error-not-bit = “{ $name }” has several lines: take one with an index or compare it with a bit string.
logic-error-twice = “{ $name }” is assigned twice.
logic-error-order = “{ $name }” is used before its formula: move that formula above.
logic-error-input-output = “{ $name }” is the name of an input and cannot be an output.
logic-error-too-many = Over the limit of { $limit }: at most 32 outputs, 32 lines in one input and 96 input lines in all.
logic-error-too-deep = Nested more than { $limit } deep: split the formula.
logic-error-too-long = The text is longer than { $limit } bytes.
logic-error-more = { $count } more issues are not shown.
decoder-parallel-bus-d = Data (D)
decoder-parallel-bus-a = Address (A, optional)
decoder-parallel-signal-rd = Read strobe (RD, optional)
decoder-parallel-signal-wr = Write strobe (WR, optional)
decoder-parallel-signal-iord = I/O read strobe (IORD, optional)
decoder-parallel-signal-iowr = I/O write strobe (IOWR, optional)
decoder-parallel-signal-e = Enable strobe (E, optional)
decoder-parallel-signal-psen = Program store enable (PSEN, optional)
decoder-parallel-signal-ale = Address latch enable (ALE, optional)
decoder-parallel-signal-rw = Read/write (R/W, optional)
decoder-parallel-signal-cs = Chip select (CS, optional)
decoder-parallel-signal-io-m = I/O or memory (IO/M, optional)
decoder-parallel-signal-rs = Register select (RS, optional)
decoder-parallel-signal-ready = Ready (READY, optional)
decoder-parallel-option-preset = Preset
decoder-parallel-preset-none = None
decoder-parallel-preset-memory = Memory (RD, WR, CS active low)
decoder-parallel-preset-i8080 = Intel 8080 (IO/M)
decoder-parallel-preset-m6800 = Motorola 6800 (E, R/W)
decoder-parallel-preset-i8051 = Intel 8051 (ALE, PSEN, AD)
decoder-parallel-preset-multibus = Multibus (XACK)
decoder-parallel-preset-hd44780 = HD44780 display, wired directly
decoder-parallel-preset-hd44780-backpack = HD44780 display through a PCF8574 backpack
decoder-parallel-option-rd-level = RD active level
decoder-parallel-option-wr-level = WR active level
decoder-parallel-option-iord-level = IORD active level
decoder-parallel-option-iowr-level = IOWR active level
decoder-parallel-option-psen-level = PSEN active level
decoder-parallel-option-e-level = E active level
decoder-parallel-option-ale-level = ALE active level
decoder-parallel-option-cs-level = CS active level
decoder-parallel-option-rd-edge = RD sampling edge
decoder-parallel-option-wr-edge = WR sampling edge
decoder-parallel-option-iord-edge = IORD sampling edge
decoder-parallel-option-iowr-edge = IOWR sampling edge
decoder-parallel-option-psen-edge = PSEN sampling edge
decoder-parallel-option-e-edge = E sampling edge
decoder-parallel-option-rw-read = R/W level of a read
decoder-parallel-option-io-m-io = IO/M level of I/O
decoder-parallel-option-settle = Settle time without strobes (samples)
decoder-parallel-choice-low = Low
decoder-parallel-choice-high = High
decoder-parallel-choice-end = End of the pulse
decoder-parallel-choice-start = Start of the pulse
ann-parallel-write-max = W { $value }
ann-parallel-write-full = W { $second }
ann-parallel-write = W { $third }
ann-parallel-write-bare = W
ann-parallel-read-max = R { $value }
ann-parallel-read-full = R { $second }
ann-parallel-read = R { $third }
ann-parallel-read-bare = R
ann-parallel-cycle-max = { $value }
ann-parallel-cycle-full = { $second }
ann-parallel-cycle = { $third }
ann-parallel-cycle-bare = ?
ann-parallel-unstable = not stable: { $value }
ann-parallel-overlap = read and write strobes together
ann-pcf8574-write-full = 0x{ $value } · { $second }
ann-pcf8574-write = 0x{ $value }
ann-pcf8574-write-bare = { $value }
ann-pcf8574-read-long = read 0x{ $value } · { $second }
ann-pcf8574-read = R { $value }
ann-pcf8574-nak-long = not acknowledged
ann-pcf8574-nak = NAK
# The context menu of a lane and the header of a bus (spec 028).
lane-menu-make-bus = Make a bus
lane-menu-show-value = Show as a value
lane-menu-show-lines = Show as lines
lane-menu-fold = Fold
lane-menu-unfold = Unfold
lane-menu-rename-bus = Rename
lane-menu-ungroup = Ungroup
bus-missing = { $count ->
    [one] missing line: { $text }
   *[other] missing lines: { $text }
}
# The refusals of the rule of names of buses, naming the channel (spec 028).
refused-bus-repeat = The channel { $text } has the same number as another line of the bus. Choose lines with different numbers. Nothing was changed.
refused-bus-other-prefix = The name of channel { $text } does not start like the names of the other lines. Choose lines whose names share a prefix, such as D0 to D7. Nothing was changed.
refused-bus-no-number = The name of channel { $text } does not end with a number. Choose lines named with a number, such as D0 to D7, or rename the channel. Nothing was changed.
refused-bus-in-bus = The channel { $text } is already a line of a bus. Choose other lines, or ungroup that bus first. Nothing was changed.
refused-bus-too-wide = The lines up to channel { $text } span more than 32 numbers. Choose lines that span at most 32 numbers. Nothing was changed.
refused-bus-too-few = A bus needs at least two lines, and channel { $text } has no line next to it with the same prefix. Select the lines to group, or rename the channels. Nothing was changed.
channel-picker-group-buses = Buses
channel-picker-bus-lines = { $count ->
    [one] { FORMAT_NUMBER($count) } line
   *[other] { FORMAT_NUMBER($count) } lines
}
notice-bus-lines-left-out = The bus has more lines than the decoder reads; these were left out: { $text }.
