### status: draft
### The user-facing text of every stable error code. The key of a message is `error-` plus the
### error code with the dot written as a hyphen (`session.damaged` is `error-session-damaged`).
### Each message says what happened and what the user can do. The technical detail of an error is
### for the log and never appears here.

# Shown when something fails that has no message of its own (an error code added without text).
# $code is the stable error code, shown so the user can report it.
error-unexpected = Something unexpected went wrong (code { $code }). Please try again; if it keeps happening, report it with the log file.

### Devices

# Starting a capture on a device that another capture is already using.
error-device-busy = This device is already in use by another capture. Stop that capture or choose another device.
# The device was unplugged while it was in use.
error-device-disconnected = The device was disconnected. Everything captured so far is kept. Reconnect the device and start a new capture.
# The driver of the device reported a failure.
error-device-driver_error = The device reported an error and the capture stopped. Everything captured so far is kept. Unplug and reconnect the device, then try again.
# The driver of the device failed in a way it should not (a contained internal failure).
error-device-driver_panic = The driver for this device stopped unexpectedly. Everything captured so far is kept. Reconnect the device and try again; if it keeps happening, report it with the log file.
# The device described its own abilities in a way that makes no sense.
error-device-invalid_capabilities = The device described itself in a way the program cannot use, so it is not available. Reconnect it, and if the problem stays, report it with the log file.
# The requested number of samples cannot be captured by this device.
error-device-invalid_capture_length = The requested capture length is not possible for this device. Choose a shorter length or a different device.
# The selected channels are not channels of this device.
error-device-invalid_channel = The selected channels are not available on this device. Choose channels the device has.
# An action was requested at a moment when it cannot be done.
error-device-invalid_state = That action is not possible right now. Wait for the current operation to finish and try again.
# A capture of the chosen length might not fit in the memory the program may use.
error-device-memory_budget = A capture of this length might not fit in memory. Choose a shorter capture or allow the program to use more memory.
# The chosen device is not in the list of connected devices.
error-device-not_found = The device is not connected or is no longer available. Check the connection and refresh the device list.
# The communication with the device (USB or serial) failed.
error-device-transport = Communication with the device failed. Everything captured so far is kept. Check the cable and the USB port, then try again.
# A trigger was set but its condition never happened in the allowed time.
error-device-trigger_timeout = The trigger condition did not occur in time, so the capture did not start. Check the trigger settings and the signal, or capture without a trigger.
# The device stopped answering.
error-device-unresponsive = The device stopped responding. Everything captured so far is kept. Unplug and reconnect it, then try again.
# The chosen sample rate is not one of the device's rates.
error-device-unsupported_sample_rate = This device cannot capture at the chosen sample rate. Choose one of the rates the device offers.
# The chosen trigger kind is not supported by the device.
error-device-unsupported_trigger = This device does not support the chosen trigger. Choose a trigger the device offers or capture without one.
error-device-unsupported_bursts = This device does not support that many captures in a row (bursts). Choose fewer bursts or capture once.

### Session files

# The user cancelled saving or opening a session.
error-session-cancelled = The operation was cancelled. Nothing was changed.
# A checksum of the session file does not match (the file was damaged on disk or in transfer).
error-session-damaged = The session file is damaged and cannot be opened. If you have a backup copy of the file, open that instead.
# The session file is well formed but its content contradicts itself.
error-session-inconsistent = The session file contains data that does not make sense, so it cannot be opened. If you have a backup copy of the file, open that instead.
# An internal problem while saving or opening a session.
error-session-internal = The program hit an unexpected problem while handling the session file. Please try again; if it keeps happening, report it with the log file.
error-session-decoders_dropped = The decoders in this file were set up by an earlier version of the program and cannot be read, so the file opened without them. Everything captured, the view and the markers are kept. Add the decoders again if you need them.
# The file name, the folder or another input of a save is unusable.
error-session-invalid_input = The file name or location cannot be used. Choose another file name or folder.
# Reading the session file failed (missing, no permission, in use).
error-session-io_read = The session file could not be read. Check that the file exists and that you may open it, then try again.
# Writing the session file failed (disk full, no permission, folder missing).
error-session-io_write = The session file could not be saved. Your existing file was not changed. Check that there is free disk space and that you may write to the folder, or choose another location.
# The session would not fit in the memory the program may use.
error-session-memory_budget = This session is too large to open with the current memory limit. Allow the program to use more memory or open a smaller file.
# The file is not a session file (another format, or random data).
error-session-not_a_session = This file is not a session file from this program. Choose a file that was saved by it.
# A size or a count in the file is larger than the program allows.
error-session-too_large = This session file is larger than the program allows. Open a smaller file.
# The file ends too early (cut off while copying or saving).
error-session-truncated = The session file is incomplete, probably because it was cut off while being copied or saved. If you have a backup copy, open that instead.
# The file contains a required part this version does not know.
error-session-unknown_critical_section = This session file needs a newer version of the program. Update the program to open it.
# The file was written by a newer, incompatible version.
error-session-unsupported_version = This session file was made by a newer version of the program. Update the program to open it.
# The background task of saving or opening failed unexpectedly.
error-session-worker_failed = Saving or opening the session stopped unexpectedly. Your data in the program was not changed. Please try again; if it keeps happening, report it with the log file.

### Captured signal storage

# A channel number that the capture does not have was requested.
error-storage-channel_out_of_range = That channel does not exist in this capture. Choose a channel the capture has.
# A block of data without samples arrived.
error-storage-chunk_empty = The device delivered an empty block of data. Try again; if it keeps happening, report it with the log file.
# A block of data did not continue where the capture ended.
error-storage-chunk_out_of_order = Data arrived out of order, so the capture was stopped. Everything captured so far is kept. Try again; if it keeps happening, report it with the log file.
# A decoder wrote the levels of one of its virtual channels out of order.
error-storage-derived_out_of_order = The decoder produced the signal of a virtual channel out of order, so that part was not kept. The capture is not changed. Please report it with the log file.
# A block of data was larger than the program accepts at once.
error-storage-chunk_too_large = The device delivered more data at once than the program accepts. Try again with a lower sample rate.
# Data was added to a capture that has already been finished.
error-storage-closed = The capture is already finished and cannot take more data. Start a new capture.
# An internal problem of the signal storage.
error-storage-internal = The program hit an unexpected problem while storing the capture. Everything captured so far is kept. Please report it with the log file.
# The number of channels is outside what a capture can hold.
error-storage-invalid_channel_count = The number of channels is not supported. Choose between 1 and 32 channels.
# A gap (lost samples) was described with a length that cannot be right.
error-storage-invalid_gap = A gap in the capture was described incorrectly. Everything captured so far is kept. Please report it with the log file.
# The memory or size limits of a capture are outside the allowed range.
error-storage-invalid_limits = The memory or size limits are not valid. Open the settings and enter valid values.
# The view asked for a number of pixel columns that is not allowed.
error-storage-invalid_pixels = The view could not be drawn at that width. Resize the window or change the zoom and try again.
# A long operation on the capture (a crop) was cancelled.
error-storage-cancelled = The operation was cancelled. Nothing was changed.
# A stored capture breaks the rules a capture must follow.
error-storage-invalid_restore = The stored capture does not follow the rules for captures, so it cannot be opened. If you have a backup copy of the file, open that instead.
# The sample rate is zero.
error-storage-invalid_sample_rate = The sample rate must be greater than zero. Enter a valid sample rate.
# The part of the capture to show has its end before its start.
error-storage-invalid_window = The part of the capture to show is not valid. Select a range that starts before it ends.
# The capture reached the memory limit.
error-storage-memory_limit = The capture reached the memory limit and stopped. Everything captured so far is kept. Save it, then raise the memory limit or capture less data.
# The capture grew longer than the largest position the program can address.
error-storage-position_overflow = The capture became longer than the program can handle and was stopped. Everything captured so far is kept. Save it and capture in shorter parts.

### Application and settings

# The settings file exists but cannot be read; the defaults are used.
error-host-settings_unreadable = The settings file could not be read, so the default settings are used. Check that you have permission to read the file; your choices will be saved again when you change them.
# The settings file is damaged or from another version; the defaults are used.
error-host-settings_invalid = The settings file is damaged or from a different version, so the default settings are used. Choose your settings again; they will be saved when you change them.
# The settings could not be saved.
error-host-settings_write = Your settings could not be saved and will be lost when you close the program. Check that the settings folder exists and that you can write to it.
# The saved view (channel names, colours, markers) of an opened session is invalid.
error-host-view_invalid = The saved view of this session (channel names, colours and markers) could not be restored, so the defaults are shown. The captured signals are not affected. Choose the names and colours again if you want them.
error-host-layout_invalid = The saved heights of the signals in this session could not be restored, so the automatic heights are shown. The captured signals are not affected. Choose the heights again if you want them.
error-host-virtual_lanes_invalid = The virtual channels shown as signals in this session could not be restored, so they are not shown. The captured signals and the decoders are not affected. Choose them again in the decoder's menu if you want them.
error-host-buses_invalid = The buses of this session could not be restored, so the channels are shown one by one. The captured signals and the decoders are not affected. If you want them, select the lines and make the buses again.
# The signal view could not be drawn.
error-host-render_failed = The signals could not be drawn. The capture is not affected and can still be saved. Resize the window or change the zoom; if it keeps happening, report it with the log file.
# A command failed unexpectedly (a contained panic or an impossible state).
error-host-internal = An unexpected problem occurred while carrying out your command, and it was not carried out. Your capture is not affected. Please try again; if it keeps happening, report it with the log file.
# An action is not valid in the current state.
error-host-invalid_command = That action is not possible right now. Wait for the current operation to finish and try again.

# Decoders: faults, refused choices and the saved decoder setup.
error-decoder-failed = A decoder stopped with an error. The annotations it produced before that are kept and marked incomplete. Try changing its settings or running it again; the capture is not affected.
error-decoder-panicked = A decoder failed unexpectedly. The annotations it produced before that are kept and marked incomplete. Try running it again; if it keeps happening, report it with the log file. The capture is not affected.
error-decoder-not_responding = A decoder stopped responding and was abandoned. What it produced before is kept and marked incomplete. Try running it again or removing it; the capture is not affected.
error-decoder-memory_limit = The decoder results reached the memory limit, so decoding stopped. Everything found so far is kept and marked incomplete. Try removing other decoders or raising the limit in the settings.
error-decoder-annotation_limit = A decoder reached the limit on the number of annotations and stopped. Everything found so far is kept and marked incomplete. Choose stricter settings or decode a shorter part of the capture.
error-decoder-invalid_output = A decoder produced some results that were not valid. They were skipped; the valid results are shown. If you see this again, report it with the log file.
error-decoder-invalid_setup = That setup choice is not valid for this decoder, so nothing was changed. Choose another channel or value.
error-decoder-stack_cycle = That choice would make decoders depend on each other in a circle, so nothing was changed. Choose a different source.
error-decoder-stack_incompatible = That decoder cannot read the results of the chosen decoder, so nothing was changed. Choose a different source.
error-decoder-stack_too_deep = That chain of decoders would be too long, so nothing was changed. Choose a shorter chain.
error-decoder-too_many_instances = The limit on decoders for one capture is reached, so no decoder was added. Try removing one first.
error-decoder-too_many_stuck = Several decoders stopped responding and are still stuck, so no new decoding is started. Try restarting the application to free them; the capture is not affected.
error-decoder-section_invalid = The decoder part of this session file is damaged. The decoders that could be read are restored; the capture and the rest of the session are not affected. Check the decoders and set up any that are missing again.
error-decoder-unknown_decoder = This session uses a decoder that this version of the application does not have. It was skipped and the rest of the session is restored. Update the application if you need that decoder.
error-decoder-options_skipped = Some saved decoder options were not understood and were skipped, so the defaults are used for them. Check the decoder settings.
error-decoder-virtual_channel_unknown = That virtual channel does not exist: its decoder was removed or no longer publishes it, so nothing was changed. Choose another channel.
error-decoder-bus_size = The lines of that bus must be chosen in order, from the first, up to the number the decoder allows, so nothing was changed. Choose the next line or remove the last one.
error-decoder-source_incomplete = The decoder whose channels this one reads stopped early, so the results end where its channels end. Check that decoder, then start it again to decode the rest.
error-decoder-source_removed = The decoder whose channels this one read was removed, so those roles are now empty and the results were cleared. Choose other channels for them to decode again.

### WeAct LogicAnalyzer

# The system does not let this program open the board.
error-weact-access_denied = This program is not allowed to open the WeAct LogicAnalyzer. Check that the access rule (udev) from the documentation is installed, then unplug and reconnect the device.
# Windows: the board is not bound to the WinUSB driver.
error-weact-driver_missing = The WeAct LogicAnalyzer is not using the WinUSB driver, so it cannot be opened. Check the documentation for how to install WinUSB with Zadig, then reconnect the device.
# Another program holds the board.
error-weact-in_use = The WeAct LogicAnalyzer is in use by another program. Stop the other program (for example PulseView) and try again.
# The board refused the firmware or reports a version this program does not know.
error-weact-firmware_rejected = The WeAct LogicAnalyzer did not accept the firmware, or it reports a version this program does not know. Unplug the device, reconnect it and try again.
# The board did not come back after the firmware was loaded.
error-weact-not_renumerated = The WeAct LogicAnalyzer did not come back after its firmware was loaded. Unplug it, wait a few seconds and plug it in again.
# The board is still being prepared (start was asked too early).
error-weact-preparing = The WeAct LogicAnalyzer is still being prepared. Wait a moment and start again.
# Nothing arrived after the capture was started.
error-weact-no_data = The WeAct LogicAnalyzer did not send any data. Check the USB cable and try another USB port, then start the capture again.
# The board stopped the capture because the computer could not keep up.
error-weact-stream_stopped = The capture ended early because the computer could not keep up with the WeAct LogicAnalyzer. Everything captured so far is kept. Try a lower sample rate and avoid USB hubs and docking stations.
# The firmware image that ships with the application is unusable.
error-weact-firmware_invalid = The firmware of the WeAct LogicAnalyzer that came with this program is damaged. Please reinstall the application.
error-rp2350b-access_denied = This program is not allowed to open the serial port of the logic analyzer. Check that your user may use serial ports (on Linux, the dialout group), then reconnect the device.
error-rp2350b-port_busy = The serial port of the logic analyzer is in use by another program. Stop the other program and try again.
error-rp2350b-not_found = The logic analyzer is no longer there. Check the USB cable, reconnect the device and refresh the list.
error-rp2350b-firmware_unsupported = The firmware of this logic analyzer is not supported by this version of the program. Update the firmware (Capture menu, Restart into bootloader, then copy the new firmware file to the drive that appears) or update the program, and try again.
error-rp2350b-request_refused = The logic analyzer did not accept these capture settings. Check the sample rate, the trigger and the lengths against what the device offers, then start again.
error-rp2350b-stream_stopped = The capture ended early. Everything captured so far is kept. Check the USB cable, try another USB port and start the capture again.
error-rp2350b-protocol = The logic analyzer sent an answer this program does not understand. Reconnect the device and try again; if it happens again, update the firmware.
error-rp2350b-timeout = The logic analyzer did not answer in time. Check the USB cable, reconnect the device and try again.
error-rp2350b-disconnected = The logic analyzer was unplugged. Everything captured so far is kept. Reconnect the device and start again.
error-rp2350b-chain_incomplete = A board of the chain of logic analyzers is missing or did not answer. Check that every board of the chain is connected and on a USB port, reconnect it and try again.
error-rp2350b-chain_mismatch = The boards of the chain run different firmware versions. Update the firmware of all of them to the same version (Capture menu, Restart into bootloader) and try again.

### mcupro Logic16 clone

error-logic16-access_denied = The system does not let this program open the mcupro Logic16 clone. Check that the access rule (udev) from the documentation is installed, then unplug and reconnect the device.
error-logic16-driver_missing = The mcupro Logic16 clone is not using the WinUSB driver, so it cannot be opened. Check the documentation for how to install WinUSB with Zadig, then reconnect the device.
error-logic16-in_use = The mcupro Logic16 clone is in use by another program. Close the other program (for example PulseView or another logic analyzer program) and try again.
error-logic16-firmware_invalid = The firmware of the mcupro Logic16 clone that came with this program is damaged. Please reinstall the application.
error-logic16-not_renumerated = The mcupro Logic16 clone did not come back after its firmware was loaded. Unplug it, wait a few seconds and plug it in again.
error-logic16-preparing = The mcupro Logic16 clone is still being prepared. Wait a moment and start again.
error-logic16-no_answer = The mcupro Logic16 clone did not answer after its firmware was loaded. Unplug it, wait a few seconds and plug it in again.
error-logic16-unsupported_board = This Logic16-compatible board is not supported: only the mcupro clone is. Other variants and the original board cannot be used with this program.
error-logic16-no_data = The mcupro Logic16 clone did not send any data. Check the USB cable and try another USB port, then start the capture again.
error-logic16-stream_stopped = The capture ended early because the computer could not keep up with the mcupro Logic16 clone. Everything captured so far is kept. Try fewer channels or a lower sample rate, and avoid USB hubs and docking stations.

### Tabs
# A tab could not be written to its temporary file and stays in memory.
error-host-tab_unload_failed = A tab could not be kept on disk, so it stays in memory. Check that there is free space in the data folder; the program will try again later.
# The list of tabs of the previous run could not be read.
error-host-tabs_file_damaged = The tabs of the previous run could not be restored, so the program starts with an empty Capture tab. Files you saved yourself are not affected: Open them again from the File menu.
error-channel-name_taken = That name is already used by another channel (names are compared ignoring case, and with the default labels of unnamed channels). Choose a different name.
error-channel-name_has_dot = A channel name cannot contain a dot, because the dot separates a decoder from its channel in names such as pcf8574_1.P0. Choose a name without a dot.
error-bus-repeat = Two lines of the bus have the same number. Choose lines with different numbers. Nothing was changed.
error-bus-other_prefix = The names of the lines do not share one prefix. Choose lines whose names share a prefix, such as D0 to D7. Nothing was changed.
error-bus-no_number = The name of a line does not end with a number. Choose lines named with a number, such as D0 to D7, or rename the channel. Nothing was changed.
error-bus-in_bus = A channel is already a line of a bus. Choose other lines, or ungroup that bus first. Nothing was changed.
error-bus-too_wide = The lines span more than 32 numbers. Choose lines that span at most 32 numbers. Nothing was changed.
error-bus-too_few = A bus needs at least two lines with the same prefix. Select the lines to group, or rename the channels. Nothing was changed.
error-bus-name_has_dot = A bus name cannot contain a dot. Choose a name without a dot.
error-bus-name_taken = That name is already used by a channel or a bus. The case counts: Data and DATA are different names. Choose a different name.
error-bus-line_rename = That name would break the bus this channel is a line of. Ungroup the bus first, then rename the channel. Nothing was changed.
error-bus-line_moved = A line of a bus moves with its bus. Drag the header of the bus instead, or ungroup the bus first. Nothing was changed.
error-bus-line_in_bus = This channel is a line of a bus, so its lane stays shown. Ungroup the bus first, then hide the channel. Nothing was changed.
error-bus-pick_value_lane = A bus shown as a value can only fill the first line of a bus of a decoder. Choose a single channel for this line, or show the bus as lines. Nothing was changed.
error-decoder-pick_not_a_channel = That lane shows a decoder's results, not a channel, so nothing was assigned. Choose the lane of a channel instead, or press Escape to stop picking.
error-decoder-text_invalid = The text has errors, so nothing was changed. Check the places marked in it, correct them and apply the text again.
error-decoder-input_in_use = The input is in use. Nothing was changed. Choose a name no other input or output has, or remove the input from the formulas first.
