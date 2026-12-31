//! Makes the voice behind a question small enough to send: Opus in an Ogg
//! file, about 3 KB a second.

use ogg::{PacketWriteEndInfo, PacketWriter};
use opus::{Application, Bitrate, Channels, Encoder};

/// What the listening model hears, and what comes in here.
const RATE: u32 = 16_000;
/// The server takes no longer one; see `apps/questions/src/clip.ts`.
const LONGEST_SECONDS: usize = 15;
/// 20 ms.
const FRAME: usize = RATE as usize / 50;
const BITS_A_SECOND: i32 = 24_000;
/// Opus counts at 48 kHz whatever goes in.
const COUNTS: u64 = 3;
/// Any number: there is one stream in the file.
const STREAM: u32 = 1;

/// `sound` as a file. `None` when it is too long, empty, or can't be written.
/// Nothing but the sound is in it: no time, no name, no computer.
pub fn ogg(sound: &[f32]) -> Option<Vec<u8>> {
    if sound.is_empty() || sound.len() > LONGEST_SECONDS * RATE as usize {
        return None;
    }
    let mut encoder = Encoder::new(RATE, Channels::Mono, Application::Voip).ok()?;
    encoder.set_bitrate(Bitrate::Bits(BITS_A_SECOND)).ok()?;
    let delay = usize::try_from(encoder.get_lookahead().ok()?).ok()?;

    let mut head = b"OpusHead\x01\x01".to_vec();
    head.extend(u16::try_from(delay as u64 * COUNTS).ok()?.to_le_bytes());
    head.extend(RATE.to_le_bytes());
    head.extend([0, 0, 0]);
    let mut tags = b"OpusTags".to_vec();
    tags.extend([0; 8]);

    let mut file = Vec::new();
    let mut pages = PacketWriter::new(&mut file);
    let mut write = |packet: Vec<u8>, end, at| pages.write_packet(packet, STREAM, end, at).ok();
    write(head, PacketWriteEndInfo::EndPage, 0)?;
    write(tags, PacketWriteEndInfo::EndPage, 0)?;
    // The end comes out of the encoder late, so it is given that much more.
    let all = sound.len() + delay;
    for start in (0..all).step_by(FRAME) {
        let mut frame = vec![0.0; FRAME];
        let left = sound.get(start..).unwrap_or_default();
        let given = left.len().min(FRAME);
        frame[..given].copy_from_slice(&left[..given]);
        let packet = encoder.encode_vec_float(&frame, 1_500).ok()?;
        let last = start + FRAME >= all;
        let (end, played) = if last {
            (PacketWriteEndInfo::EndStream, all)
        } else {
            (PacketWriteEndInfo::NormalPacket, start + FRAME)
        };
        write(packet, end, played as u64 * COUNTS)?;
    }
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hum(seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .map(|at| (at as f32 * 220.0 * std::f32::consts::TAU / RATE as f32).sin() * 0.4)
            .collect()
    }

    /// Read back as the server and any player would.
    #[test]
    fn a_clip_holds_the_sound_and_nothing_more() {
        let sound = hum(2.0);
        let file = ogg(&sound).unwrap();
        assert!(file.len() < 10_000, "{}", file.len());
        let mut packets = ogg::PacketReader::new(std::io::Cursor::new(&file));
        let head = packets.read_packet_expected().unwrap().data;
        assert!(head.starts_with(b"OpusHead"));
        let delay = usize::from(u16::from_le_bytes([head[10], head[11]])) / COUNTS as usize;
        assert_eq!(
            packets.read_packet_expected().unwrap().data,
            b"OpusTags\0\0\0\0\0\0\0\0"
        );
        let mut decoder = opus::Decoder::new(RATE, Channels::Mono).unwrap();
        let (mut played, mut ends_at) = (Vec::new(), 0);
        while let Some(packet) = packets.read_packet().unwrap() {
            let mut frame = vec![0.0; FRAME];
            decoder
                .decode_float(&packet.data, &mut frame, false)
                .unwrap();
            played.extend(frame);
            ends_at = packet.absgp_page();
        }
        assert_eq!(ends_at, (sound.len() + delay) as u64 * COUNTS);
        let loud = |sound: &[f32]| sound.iter().map(|at| at * at).sum::<f32>() / sound.len() as f32;
        let played = &played[delay..delay + sound.len()];
        assert!((loud(played) / loud(&sound) - 1.0).abs() < 0.2);
    }

    #[test]
    fn a_long_one_or_none_is_not_made() {
        assert!(ogg(&hum(15.0)).is_some_and(|file| file.len() < 65_536));
        assert!(ogg(&hum(15.1)).is_none());
        assert!(ogg(&[]).is_none());
    }
}
