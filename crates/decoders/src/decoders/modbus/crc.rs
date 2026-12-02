//! The check value of a Modbus RTU message: CRC-16/MODBUS (polynomial 0xA001 reflected, initial value
//! 0xFFFF), sent low byte first (`specs/021-modbus-rtu-decoder/research.md`, R16).

/// The table of the reflected polynomial 0xA001, made at compile time (the indexes are below 256 by the loop).
#[allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]
const TABLE: [u16; 256] = {
    let mut table = [0_u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u16;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xA001
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

/// The CRC-16/MODBUS of `bytes`.
#[must_use]
pub fn crc16(bytes: &[u8]) -> u16 {
    let mut crc = 0xFFFF_u16;
    for byte in bytes {
        let index = usize::from((crc ^ u16::from(*byte)) & 0xFF);
        crc = (crc >> 8) ^ TABLE.get(index).copied().unwrap_or(0);
    }
    crc
}

/// The two bytes of the check value as they are sent: low byte first.
#[must_use]
pub fn crc_bytes(bytes: &[u8]) -> [u8; 2] {
    crc16(bytes).to_le_bytes()
}
