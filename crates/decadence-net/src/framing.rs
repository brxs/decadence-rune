//! Length-prefixed JSON framing over QUIC bidirectional streams and unreliable datagrams.
//!
//! Stream frame wire format:
//! - `4 bytes` big-endian `u32`: payload length `N` (`0` = handshake / keepalive no-op)
//! - `N bytes`: UTF-8 JSON payload

use iroh::endpoint::{ReadExactError, RecvStream, SendStream};
use serde::{Serialize, de::DeserializeOwned};

/// Maximum accepted JSON frame size (4 MiB) to guard against malformed length prefixes.
pub const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;

/// Encodes a serializable message into a length-prefixed (`u32` BE + JSON) byte buffer.
pub fn encode_frame<T: Serialize>(msg: &T) -> Result<Vec<u8>, String> {
    let json = serde_json::to_vec(msg).map_err(|e| format!("json serialize error: {e}"))?;
    if json.len() > MAX_FRAME_BYTES {
        return Err(format!(
            "frame too large: {} bytes (max {})",
            json.len(),
            MAX_FRAME_BYTES
        ));
    }
    let len = json.len() as u32;
    let mut framed = Vec::with_capacity(4 + json.len());
    framed.extend_from_slice(&len.to_be_bytes());
    framed.extend_from_slice(&json);
    Ok(framed)
}

/// Encodes a serializable message into raw JSON bytes (for QUIC datagrams).
pub fn encode_datagram<T: Serialize>(msg: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec(msg).map_err(|e| format!("json serialize error: {e}"))
}

/// Decodes a message from raw JSON datagram bytes.
pub fn decode_datagram<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("json datagram deserialize error: {e}"))
}

/// Writes an already-framed buffer (`u32` BE length + JSON) to a QUIC [`SendStream`].
pub async fn write_framed(send: &mut SendStream, framed: &[u8]) -> Result<(), String> {
    send.write_all(framed)
        .await
        .map_err(|e| format!("stream write error: {e}"))
}

/// Sends a zero-length handshake frame so the remote peer's `accept_bi()` resolves immediately.
pub async fn write_handshake(send: &mut SendStream) -> Result<(), String> {
    send.write_all(&0u32.to_be_bytes())
        .await
        .map_err(|e| format!("stream handshake write error: {e}"))
}

/// Reads the next length-prefixed JSON frame from a QUIC [`RecvStream`].
///
/// - Skips zero-length handshake/keepalive frames automatically.
/// - Returns `Ok(None)` when the peer closes the stream cleanly.
pub async fn read_frame<T: DeserializeOwned>(recv: &mut RecvStream) -> Result<Option<T>, String> {
    loop {
        let mut len_buf = [0u8; 4];
        match recv.read_exact(&mut len_buf).await {
            Ok(()) => {}
            Err(ReadExactError::FinishedEarly(0)) => return Ok(None),
            Err(ReadExactError::FinishedEarly(n)) => {
                return Err(format!("stream truncated mid-header ({n}/4 bytes)"));
            }
            Err(ReadExactError::ReadError(e)) => {
                return Err(format!("stream read error: {e}"));
            }
        }

        let len = u32::from_be_bytes(len_buf) as usize;
        if len == 0 {
            // Zero-length handshake or keepalive frame; continue to next frame.
            continue;
        }
        if len > MAX_FRAME_BYTES {
            return Err(format!(
                "incoming frame exceeds max size: {len} > {MAX_FRAME_BYTES}"
            ));
        }

        let mut payload = vec![0u8; len];
        match recv.read_exact(&mut payload).await {
            Ok(()) => {}
            Err(ReadExactError::FinishedEarly(n)) => {
                return Err(format!("stream truncated mid-payload ({n}/{len} bytes)"));
            }
            Err(ReadExactError::ReadError(e)) => {
                return Err(format!("stream payload read error: {e}"));
            }
        }

        let msg = serde_json::from_slice::<T>(&payload)
            .map_err(|e| format!("json frame deserialize error: {e}"))?;
        return Ok(Some(msg));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use decadence_core::protocol::ClientMsg;

    #[test]
    fn encode_frame_prefixes_big_endian_length() {
        let msg = ClientMsg::Ping { seq: 42 };
        let framed = encode_frame(&msg).expect("encode_frame should succeed");
        assert!(framed.len() > 4);
        let len = u32::from_be_bytes([framed[0], framed[1], framed[2], framed[3]]) as usize;
        assert_eq!(len, framed.len() - 4);
        let decoded: ClientMsg =
            serde_json::from_slice(&framed[4..]).expect("json should round-trip");
        assert_eq!(decoded, msg);
    }

    #[test]
    fn datagram_round_trip() {
        let msg = ClientMsg::ChannelProgress {
            progress: 0.75,
            tilt_x: -0.25,
        };
        let bytes = encode_datagram(&msg).expect("encode_datagram should succeed");
        let decoded: ClientMsg = decode_datagram(&bytes).expect("decode_datagram should succeed");
        assert_eq!(decoded, msg);
    }
}
