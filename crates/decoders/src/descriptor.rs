//! The static description of a decoder (`data-model.md`, "Decoder descriptor").
//!
//! A descriptor is plain immutable data, defined once by the decoder. The application builds the
//! list of decoders, the configuration dialog, the lane and the saved setup from it, so a new
//! decoder needs nothing else (spec SC-012). Texts are referred to by static message keys.

/// The most rows a decoder's lane can have.
pub const MAX_LANE_ROWS: usize = 3;
/// The most signal roles a decoder can have.
pub const MAX_SIGNALS: usize = 16;
/// The most options a decoder can have.
pub const MAX_OPTIONS: usize = 16;
/// The longest identifier (decoder id, role, option, choice value), in characters.
pub const MAX_ID_LEN: usize = 48;
/// The most virtual channels a decoder can publish (decoder API 2.0).
pub const MAX_VIRTUAL_CHANNELS: usize = 32;
/// The longest name of a virtual channel, in bytes.
pub const MAX_VIRTUAL_NAME_LEN: usize = 16;
/// The most lines of one bus (decoder API 2.0).
pub const MAX_BUS_LINES: u8 = 32;
/// The longest prefix of a bus, in bytes.
pub const MAX_BUS_PREFIX_LEN: usize = 8;
/// The most channels one instance reads: its signal roles plus the maximum lines of its buses.
pub const MAX_CHANNELS_READ: usize = 96;

/// How the blocks of the two bands of a lane are outlined (decoder API 1.3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BlockOutline {
    /// Rectangles: parts of a packet side by side, as the I2C lane draws them.
    #[default]
    Rectangle,
    /// Elongated hexagons with a point at each end, `<  0x9F  >`: values that each stand for one
    /// word of a bus, as logic analyzers usually draw them.
    Hexagon,
}

/// What a decoder reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// The channels of the capture.
    Signals,
    /// The output items of this kind of another instance (stacking).
    Items(&'static str),
    /// The output items of this kind of up to four other instances, one for each named role (decoder API
    /// 1.4): a decoder that reads, say, the two directions of a link. Each role is optional, at
    /// least one must be given in a complete setup.
    ItemRoles {
        /// The kind of item read.
        kind: &'static str,
        /// The roles, in the order they are shown.
        roles: &'static [InputRole],
    },
}

/// One item input of a decoder that reads several instances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputRole {
    /// The role, unique in the decoder.
    pub role: &'static str,
    /// The message key of the label.
    pub label: &'static str,
}

/// The most item inputs of one decoder.
pub const MAX_ITEM_ROLES: usize = 4;

/// One signal role of a decoder (a pin it needs, such as a clock or a data line).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signal {
    /// The role, unique in the decoder.
    pub role: &'static str,
    /// The message key of the label.
    pub label: &'static str,
    /// Whether a channel must be assigned.
    pub required: bool,
    /// Whether this role may use a channel another role also uses.
    pub may_share: bool,
}

/// A channel a decoder publishes (decoder API 2.0): the next decoders read it like a physical one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtualChannel {
    /// The name: ASCII letters and digits, starting with a letter, at most
    /// [`MAX_VIRTUAL_NAME_LEN`] bytes, unique in the decoder (`P0`).
    pub name: &'static str,
}

/// A bus (decoder API 2.0): a group of signal roles `{prefix}0` to `{prefix}{max - 1}`, assigned in
/// order from line 0 with no gap. Its lines are ordinary roles of the setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bus {
    /// Lowercase ASCII letters, at most [`MAX_BUS_PREFIX_LEN`] bytes, unique among the buses; also
    /// the name of the bus in the reader (`d` for the lines `d0`, `d1`, ...).
    pub prefix: &'static str,
    /// The message key of the label.
    pub label: &'static str,
    /// The lines a complete setup needs (0: the bus is optional).
    pub min: u8,
    /// The most lines, 1 to [`MAX_BUS_LINES`], at least `min`.
    pub max: u8,
}

impl Bus {
    /// The role of line `line`: `{prefix}{line}`.
    #[must_use]
    pub fn line_role(&self, line: u8) -> String {
        format!("{}{line}", self.prefix)
    }
}

/// The type of an option and the rules of its values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionKind {
    /// One of a fixed list of `(value id, message key of the label)`.
    Choice {
        /// The choices; not empty.
        choices: &'static [(&'static str, &'static str)],
        /// The default; one of the value ids.
        default: &'static str,
    },
    /// A whole number between `min` and `max`, both inclusive.
    Integer {
        /// The smallest value.
        min: i64,
        /// The largest value.
        max: i64,
        /// The default, inside the range.
        default: i64,
    },
    /// A switch.
    Boolean {
        /// The default.
        default: bool,
    },
}

/// One option of a decoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionSpec {
    /// The identifier, unique in the decoder.
    pub id: &'static str,
    /// The message key of the label.
    pub label: &'static str,
    /// The type and rules.
    pub kind: OptionKind,
}

/// What a decoder says about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Descriptor {
    /// The stable identifier of the decoder.
    pub id: &'static str,
    /// Bumped when saved options or behaviour change incompatibly; starts at 1.
    pub version: u16,
    /// The message key of the name.
    pub name: &'static str,
    /// The message key of the description.
    pub description: &'static str,
    /// The signal roles, in the order they are shown.
    pub signals: &'static [Signal],
    /// The options, in the order they are shown.
    pub options: &'static [OptionSpec],
    /// What the decoder reads.
    pub input: Input,
    /// The kinds of output item it produces.
    pub outputs: &'static [&'static str],
    /// Whether a generator exists for it.
    pub generator: bool,
    /// The rows of spans and marks of its lane, 1 to [`MAX_LANE_ROWS`] (decoder API 1.2); a decoder that
    /// draws blocks of the two bands says 2.
    pub lane_rows: u8,
    /// Roles of which at least one must be assigned a channel in a complete setup (decoder API 1.3);
    /// empty for a decoder with no such rule. Each must be a role that is not `required`.
    pub needs_one_of: &'static [&'static str],
    /// How the blocks of its lane are outlined (decoder API 1.3).
    pub block_outline: BlockOutline,
    /// The buses it reads, in the order they are shown (decoder API 2.0); empty for most decoders.
    pub buses: &'static [Bus],
    /// The channels it publishes (decoder API 2.0); empty for a decoder that publishes none.
    pub virtual_channels: &'static [VirtualChannel],
}

/// Splits a role into a prefix of lowercase letters and a number without leading zeros.
pub(crate) fn split_line(role: &str) -> Option<(&str, u8)> {
    let digits = role.find(|c: char| c.is_ascii_digit())?;
    let (prefix, number) = role.split_at(digits);
    if prefix.is_empty()
        || !prefix.chars().all(|c| c.is_ascii_lowercase())
        || !number.chars().all(|c| c.is_ascii_digit())
        || (number.len() > 1 && number.starts_with('0'))
    {
        return None;
    }
    Some((prefix, number.parse().ok()?))
}

fn is_virtual_name(name: &str) -> bool {
    name.len() <= MAX_VIRTUAL_NAME_LEN
        && name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Whether `text` is a well-formed identifier: ASCII lowercase letters, digits, `.` and `_`, at
/// most [`MAX_ID_LEN`] characters, not empty.
#[must_use]
pub fn is_identifier(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_ID_LEN
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_')
}

fn unique<'a>(mut items: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    items.all(|item| seen.insert(item))
}

impl OptionSpec {
    fn validate(&self) -> Result<(), String> {
        if !is_identifier(self.id) {
            return Err(format!("option id `{}` is not an identifier", self.id));
        }
        match self.kind {
            OptionKind::Choice { choices, default } => {
                if choices.is_empty() {
                    return Err(format!("option `{}` has no choices", self.id));
                }
                if choices.iter().any(|(value, _)| !is_identifier(value)) {
                    return Err(format!("option `{}` has a malformed choice id", self.id));
                }
                if !unique(choices.iter().map(|(value, _)| *value)) {
                    return Err(format!("option `{}` repeats a choice", self.id));
                }
                if !choices.iter().any(|(value, _)| *value == default) {
                    return Err(format!("option `{}` default is not a choice", self.id));
                }
            }
            OptionKind::Integer { min, max, default } => {
                if min > max || default < min || default > max {
                    return Err(format!("option `{}` default is outside its range", self.id));
                }
            }
            OptionKind::Boolean { .. } => {}
        }
        Ok(())
    }
}

impl Descriptor {
    /// Checks the descriptor: identifiers well formed and unique, defaults inside their ranges,
    /// counts within the limits, a first version.
    ///
    /// # Errors
    ///
    /// A short English reason for the log (a descriptor that fails is a developer error).
    pub fn validate(&self) -> Result<(), String> {
        if !is_identifier(self.id) {
            return Err(format!("decoder id `{}` is not an identifier", self.id));
        }
        if self.version == 0 {
            return Err("version starts at 1".to_owned());
        }
        if self.lane_rows == 0 || usize::from(self.lane_rows) > MAX_LANE_ROWS {
            return Err(format!("the rows of the lane are 1 to {MAX_LANE_ROWS}"));
        }
        if self.signals.len() > MAX_SIGNALS {
            return Err(format!("more than {MAX_SIGNALS} signals"));
        }
        if self.options.len() > MAX_OPTIONS {
            return Err(format!("more than {MAX_OPTIONS} options"));
        }
        for (index, role) in self.needs_one_of.iter().enumerate() {
            match self.signal(role) {
                None => return Err(format!("needs_one_of names an unknown role `{role}`")),
                Some(signal) if signal.required => {
                    return Err(format!("needs_one_of names the required role `{role}`"));
                }
                Some(_) => {}
            }
            if self.needs_one_of.iter().take(index).any(|r| r == role) {
                return Err(format!("needs_one_of repeats the role `{role}`"));
            }
        }
        if self.signals.iter().any(|s| !is_identifier(s.role)) {
            return Err("a signal role is not an identifier".to_owned());
        }
        if !unique(self.signals.iter().map(|s| s.role)) {
            return Err("a signal role is repeated".to_owned());
        }
        if !unique(self.options.iter().map(|o| o.id)) {
            return Err("an option id is repeated".to_owned());
        }
        for option in self.options {
            option.validate()?;
        }
        match self.input {
            Input::Signals => {}
            Input::Items(kind) => {
                if !is_identifier(kind) {
                    return Err("the input item kind is not an identifier".to_owned());
                }
                if !self.signals.is_empty() {
                    return Err("a decoder that reads items has no signals".to_owned());
                }
            }
            Input::ItemRoles { kind, roles } => {
                if !is_identifier(kind) {
                    return Err("the input item kind is not an identifier".to_owned());
                }
                if !self.signals.is_empty() {
                    return Err("a decoder that reads items has no signals".to_owned());
                }
                if roles.is_empty() || roles.len() > MAX_ITEM_ROLES {
                    return Err("the input roles are not one to four".to_owned());
                }
                if roles.iter().any(|r| !is_identifier(r.role)) {
                    return Err("an input role is not an identifier".to_owned());
                }
                if !unique(roles.iter().map(|r| r.role)) {
                    return Err("an input role is repeated".to_owned());
                }
            }
        }
        if self.outputs.iter().any(|kind| !is_identifier(kind))
            || !unique(self.outputs.iter().copied())
        {
            return Err("an output item kind is malformed or repeated".to_owned());
        }
        self.validate_virtual_channels()?;
        self.validate_buses()
    }

    fn validate_virtual_channels(&self) -> Result<(), String> {
        if self.virtual_channels.len() > MAX_VIRTUAL_CHANNELS {
            return Err(format!("more than {MAX_VIRTUAL_CHANNELS} virtual channels"));
        }
        if self
            .virtual_channels
            .iter()
            .any(|c| !is_virtual_name(c.name))
        {
            return Err("a virtual channel name is malformed".to_owned());
        }
        if !unique(self.virtual_channels.iter().map(|c| c.name)) {
            return Err("a virtual channel name is repeated".to_owned());
        }
        Ok(())
    }

    fn validate_buses(&self) -> Result<(), String> {
        if self.buses.is_empty() {
            return Ok(());
        }
        if !matches!(self.input, Input::Signals) {
            return Err("a decoder that reads items has no buses".to_owned());
        }
        for bus in self.buses {
            if bus.prefix.is_empty()
                || bus.prefix.len() > MAX_BUS_PREFIX_LEN
                || !bus.prefix.chars().all(|c| c.is_ascii_lowercase())
            {
                return Err(format!("bus prefix `{}` is malformed", bus.prefix));
            }
            if bus.max == 0 || bus.max > MAX_BUS_LINES || bus.min > bus.max {
                return Err(format!("bus `{}` has a wrong min or max", bus.prefix));
            }
        }
        if !unique(self.buses.iter().map(|b| b.prefix)) {
            return Err("a bus prefix is repeated".to_owned());
        }
        if let Some(signal) = self.signals.iter().find(|s| {
            split_line(s.role)
                .is_some_and(|(prefix, _)| self.buses.iter().any(|b| b.prefix == prefix))
        }) {
            return Err(format!(
                "signal `{}` reads like a line of a bus",
                signal.role
            ));
        }
        let read = self.buses.iter().fold(self.signals.len(), |sum, b| {
            sum.saturating_add(usize::from(b.max))
        });
        if read > MAX_CHANNELS_READ {
            return Err(format!("more than {MAX_CHANNELS_READ} channels read"));
        }
        Ok(())
    }

    /// The bus and line number of a role `{prefix}{n}` with `n` below the bus's `max`.
    #[must_use]
    pub fn bus_line(&self, role: &str) -> Option<(&'static Bus, u8)> {
        let (prefix, line) = split_line(role)?;
        let bus = self.buses.iter().find(|b| b.prefix == prefix)?;
        (line < bus.max).then_some((bus, line))
    }

    /// The bus with this prefix.
    #[must_use]
    pub fn bus(&self, prefix: &str) -> Option<&'static Bus> {
        self.buses.iter().find(|b| b.prefix == prefix)
    }

    /// Whether `role` is a signal role or a line of a bus of this decoder.
    #[must_use]
    pub fn reads_role(&self, role: &str) -> bool {
        self.signal(role).is_some() || self.bus_line(role).is_some()
    }

    /// The index of the virtual channel named `name`.
    #[must_use]
    pub fn virtual_channel(&self, name: &str) -> Option<u8> {
        let index = self.virtual_channels.iter().position(|c| c.name == name)?;
        u8::try_from(index).ok()
    }

    /// The signal spec of a role.
    #[must_use]
    pub fn signal(&self, role: &str) -> Option<&'static Signal> {
        self.signals.iter().find(|s| s.role == role)
    }

    /// Whether `role` is one of the item input roles of this decoder.
    #[must_use]
    pub fn has_input_role(&self, role: &str) -> bool {
        matches!(self.input, Input::ItemRoles { roles, .. } if roles.iter().any(|r| r.role == role))
    }

    /// The option spec with this id.
    #[must_use]
    pub fn option(&self, id: &str) -> Option<&'static OptionSpec> {
        self.options.iter().find(|o| o.id == id)
    }
}
