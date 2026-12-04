//! An Ogg file of Opus packets, and a voice message's waveform: what Discord
//! takes as a voice message. Mono, 48 kHz, 20 ms packets.

use base64::{Engine, engine::general_purpose::STANDARD};

/// What a decoder skips at the start: libopus's look-ahead at 48 kHz.
const PRE_SKIP: u16 = 312;
/// The samples one 20 ms packet holds.
pub const FRAME: u64 = 960;
/// The most segments an Ogg page holds.
const MOST_SEGMENTS: usize = 255;

/// The Ogg page checksum: CRC-32, polynomial 0x04C11DB7, no reflection.
fn crc(bytes: &[u8]) -> u32 {
    let mut crc = 0u32;
    for byte in bytes {
        crc ^= u32::from(*byte) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04C1_1DB7
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// One page holding `packets`, `kind` its header type (2 first, 4 last).
fn page(out: &mut Vec<u8>, kind: u8, granule: u64, serial: u32, sequence: u32, packets: &[&[u8]]) {
    let mut lacing = Vec::new();
    for packet in packets {
        let mut left = packet.len();
        while left >= 255 {
            lacing.push(255u8);
            left -= 255;
        }
        lacing.push(left as u8);
    }
    let start = out.len();
    out.extend_from_slice(b"OggS");
    out.push(0);
    out.push(kind);
    out.extend_from_slice(&granule.to_le_bytes());
    out.extend_from_slice(&serial.to_le_bytes());
    out.extend_from_slice(&sequence.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.push(lacing.len() as u8);
    out.extend_from_slice(&lacing);
    for packet in packets {
        out.extend_from_slice(packet);
    }
    let sum = crc(&out[start..]).to_le_bytes();
    out[start + 22..start + 26].copy_from_slice(&sum);
}

/// The Ogg Opus file of `packets`, each 20 ms of one channel.
pub fn ogg_opus(packets: &[Vec<u8>], serial: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut head = b"OpusHead".to_vec();
    head.push(1);
    head.push(1);
    head.extend_from_slice(&PRE_SKIP.to_le_bytes());
    head.extend_from_slice(&48_000u32.to_le_bytes());
    head.extend_from_slice(&0i16.to_le_bytes());
    head.push(0);
    page(&mut out, 2, 0, serial, 0, &[&head]);
    let mut tags = b"OpusTags".to_vec();
    let vendor = b"Yapfast";
    tags.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    tags.extend_from_slice(vendor);
    tags.extend_from_slice(&0u32.to_le_bytes());
    page(&mut out, 0, 0, serial, 1, &[&tags]);
    // Pages of whole packets that fit in the segments one page may hold.
    let mut chunks: Vec<&[Vec<u8>]> = Vec::new();
    let (mut from, mut segments) = (0, 0);
    for (index, packet) in packets.iter().enumerate() {
        let needs = packet.len() / 255 + 1;
        if segments + needs > MOST_SEGMENTS {
            chunks.push(&packets[from..index]);
            (from, segments) = (index, 0);
        }
        segments += needs;
    }
    chunks.push(&packets[from..]);
    let last = chunks.len() - 1;
    let (mut sequence, mut done) = (2, 0u64);
    for (index, chunk) in chunks.into_iter().enumerate() {
        done += chunk.len() as u64 * FRAME;
        let held: Vec<&[u8]> = chunk.iter().map(Vec::as_slice).collect();
        let kind = if index == last { 4 } else { 0 };
        page(
            &mut out,
            kind,
            done + u64::from(PRE_SKIP),
            serial,
            sequence,
            &held,
        );
        sequence += 1;
    }
    out
}

/// Discord's waveform of a recording: its loudness (0 to 1, a frame each)
/// as up to 256 bytes, base64.
pub fn waveform(levels: &[f32]) -> String {
    let buckets = levels.len().clamp(1, 256);
    let bytes: Vec<u8> = (0..buckets)
        .map(|bucket| {
            let from = bucket * levels.len() / buckets;
            let to = ((bucket + 1) * levels.len() / buckets).max(from + 1);
            let peak = levels
                .get(from..to.min(levels.len()))
                .unwrap_or_default()
                .iter()
                .fold(0.0f32, |most, level| most.max(*level));
            (peak.clamp(0.0, 1.0) * 255.0).round() as u8
        })
        .collect();
    STANDARD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pages of `file`: type, granule and packet bytes, each page's
    /// checksum checked.
    fn pages(file: &[u8]) -> Vec<(u8, u64, Vec<u8>)> {
        let mut found = Vec::new();
        let mut at = 0;
        while at < file.len() {
            assert_eq!(&file[at..at + 4], b"OggS");
            let count = usize::from(file[at + 26]);
            let body: usize = file[at + 27..at + 27 + count]
                .iter()
                .map(|lace| usize::from(*lace))
                .sum();
            let end = at + 27 + count + body;
            let mut copy = file[at..end].to_vec();
            let stored = u32::from_le_bytes(copy[22..26].try_into().unwrap());
            copy[22..26].fill(0);
            assert_eq!(crc(&copy), stored, "a page's checksum");
            found.push((
                file[at + 5],
                u64::from_le_bytes(file[at + 6..at + 14].try_into().unwrap()),
                file[at + 27 + count..end].to_vec(),
            ));
            at = end;
        }
        found
    }

    #[test]
    fn halocord_voice_file_is_an_ogg_with_opus_head_and_a_last_page() {
        let packets: Vec<Vec<u8>> = (0..300).map(|n| vec![n as u8; 40]).collect();
        let pages = pages(&ogg_opus(&packets, 7));
        assert_eq!(pages[0].0, 2, "the first page begins the stream");
        assert!(pages[0].2.starts_with(b"OpusHead"));
        assert!(pages[1].2.starts_with(b"OpusTags"));
        let audio = &pages[2..];
        assert!(audio.len() >= 2, "300 packets don't fit in one page");
        assert_eq!(audio.last().unwrap().0, 4, "the last page ends it");
        assert_eq!(
            audio.last().unwrap().1,
            300 * FRAME + u64::from(PRE_SKIP),
            "its granule counts every sample"
        );
        let held: usize = audio.iter().map(|page| page.2.len()).sum();
        assert_eq!(held, 300 * 40, "no packet is lost");
    }

    #[test]
    fn halocord_voice_file_laces_packets_over_255_bytes() {
        let packets = vec![vec![1u8; 600], vec![2u8; 255]];
        let pages = pages(&ogg_opus(&packets, 1));
        assert_eq!(pages[2].2.len(), 855);
    }

    #[test]
    fn halocord_voice_waveform_is_at_most_256_bytes_of_peaks() {
        let quiet = waveform(&[0.0, 0.0]);
        assert_eq!(quiet, STANDARD.encode([0u8, 0]));
        let long = vec![1.0f32; 1000];
        let bytes = STANDARD.decode(waveform(&long)).unwrap();
        assert_eq!(bytes.len(), 256);
        assert!(bytes.iter().all(|byte| *byte == 255));
        assert_eq!(STANDARD.decode(waveform(&[])).unwrap().len(), 1);
    }
}
