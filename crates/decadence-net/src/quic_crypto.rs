//! Pure-Rust QUIC-capable `rustls::crypto::CryptoProvider` for `iroh` on WASM.
//!
//! `rustls-rustcrypto 0.0.2-alpha` provides all TLS 1.3 cipher suites, key exchange,
//! and Ed25519 signing/verification in pure Rust, but leaves `Tls13CipherSuite::quic`
//! as `None`. This module attaches RFC 9001-compliant pure-Rust QUIC packet & header
//! protection (`AES-128-GCM`, `AES-256-GCM`, `ChaCha20-Poly1305`) so `iroh` 1.7 builds
//! and runs on `wasm32-unknown-unknown` with zero C/assembly dependencies.

use std::sync::{Arc, OnceLock};

use aes::cipher::{BlockEncrypt, KeyInit, KeyIvInit, StreamCipher, StreamCipherSeek};
use aes::{Aes128, Aes256};
use aes_gcm::aead::AeadInPlace;
use aes_gcm::{Aes128Gcm, Aes256Gcm};
use chacha20::ChaCha20;
use chacha20poly1305::ChaCha20Poly1305;
use rustls::crypto::CryptoProvider;
use rustls::crypto::cipher::{AeadKey, Iv, Nonce};
use rustls::{CipherSuite, Error, SupportedCipherSuite, Tls13CipherSuite, quic};

const TAG_LEN: usize = 16;
const SAMPLE_LEN: usize = 16;

/// Returns a process-wide pure-Rust `CryptoProvider` with full RFC 9001 QUIC support.
pub fn provider() -> Arc<CryptoProvider> {
    static PROVIDER: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    Arc::clone(PROVIDER.get_or_init(|| {
        let mut base = rustls_rustcrypto::provider();
        base.cipher_suites = base
            .cipher_suites
            .into_iter()
            .map(|suite| match suite {
                SupportedCipherSuite::Tls13(s) => {
                    let quic_alg: Option<&'static dyn quic::Algorithm> = match s.common.suite {
                        CipherSuite::TLS13_AES_128_GCM_SHA256 => Some(&AES_128_GCM_QUIC),
                        CipherSuite::TLS13_AES_256_GCM_SHA384 => Some(&AES_256_GCM_QUIC),
                        CipherSuite::TLS13_CHACHA20_POLY1305_SHA256 => {
                            Some(&CHACHA20_POLY1305_QUIC)
                        }
                        _ => s.quic,
                    };
                    let patched = Box::leak(Box::new(Tls13CipherSuite {
                        common: rustls::crypto::CipherSuiteCommon {
                            suite: s.common.suite,
                            hash_provider: s.common.hash_provider,
                            confidentiality_limit: s.common.confidentiality_limit,
                        },
                        hkdf_provider: s.hkdf_provider,
                        aead_alg: s.aead_alg,
                        quic: quic_alg,
                    }));
                    SupportedCipherSuite::Tls13(patched)
                }
                other => other,
            })
            .collect();
        Arc::new(base)
    }))
}

#[derive(Clone, Copy)]
enum QuicKind {
    Aes128Gcm,
    Aes256Gcm,
    ChaCha20Poly1305,
}

struct PureRustQuicAlg {
    kind: QuicKind,
    key_len: usize,
    confidentiality_limit: u64,
    integrity_limit: u64,
}

static AES_128_GCM_QUIC: PureRustQuicAlg = PureRustQuicAlg {
    kind: QuicKind::Aes128Gcm,
    key_len: 16,
    confidentiality_limit: 1 << 23,
    integrity_limit: 1 << 52,
};

static AES_256_GCM_QUIC: PureRustQuicAlg = PureRustQuicAlg {
    kind: QuicKind::Aes256Gcm,
    key_len: 32,
    confidentiality_limit: 1 << 23,
    integrity_limit: 1 << 52,
};

static CHACHA20_POLY1305_QUIC: PureRustQuicAlg = PureRustQuicAlg {
    kind: QuicKind::ChaCha20Poly1305,
    key_len: 32,
    confidentiality_limit: u64::MAX,
    integrity_limit: 1 << 36,
};

impl quic::Algorithm for PureRustQuicAlg {
    fn packet_key(&self, key: AeadKey, iv: Iv) -> Box<dyn quic::PacketKey> {
        let inner = match self.kind {
            QuicKind::Aes128Gcm => {
                PacketCipher::Aes128(Aes128Gcm::new_from_slice(key.as_ref()).expect("16-byte key"))
            }
            QuicKind::Aes256Gcm => {
                PacketCipher::Aes256(Aes256Gcm::new_from_slice(key.as_ref()).expect("32-byte key"))
            }
            QuicKind::ChaCha20Poly1305 => PacketCipher::ChaCha20(
                ChaCha20Poly1305::new_from_slice(key.as_ref()).expect("32-byte key"),
            ),
        };
        Box::new(PureRustPacketKey {
            cipher: inner,
            iv,
            confidentiality_limit: self.confidentiality_limit,
            integrity_limit: self.integrity_limit,
        })
    }

    fn header_protection_key(&self, key: AeadKey) -> Box<dyn quic::HeaderProtectionKey> {
        let inner = match self.kind {
            QuicKind::Aes128Gcm => {
                HeaderCipher::Aes128(Aes128::new_from_slice(key.as_ref()).expect("16-byte hp key"))
            }
            QuicKind::Aes256Gcm => {
                HeaderCipher::Aes256(Aes256::new_from_slice(key.as_ref()).expect("32-byte hp key"))
            }
            QuicKind::ChaCha20Poly1305 => {
                let mut k = [0u8; 32];
                k.copy_from_slice(key.as_ref());
                HeaderCipher::ChaCha20(k)
            }
        };
        Box::new(PureRustHeaderProtectionKey(inner))
    }

    fn aead_key_len(&self) -> usize {
        self.key_len
    }

    fn fips(&self) -> bool {
        false
    }
}

enum PacketCipher {
    Aes128(Aes128Gcm),
    Aes256(Aes256Gcm),
    ChaCha20(ChaCha20Poly1305),
}

struct PureRustPacketKey {
    cipher: PacketCipher,
    iv: Iv,
    confidentiality_limit: u64,
    integrity_limit: u64,
}

impl PureRustPacketKey {
    fn encrypt_with_nonce(
        &self,
        nonce: [u8; 12],
        header: &[u8],
        payload: &mut [u8],
    ) -> Result<quic::Tag, Error> {
        let tag_bytes: [u8; TAG_LEN] = match &self.cipher {
            PacketCipher::Aes128(c) => c
                .encrypt_in_place_detached((&nonce).into(), header, payload)
                .map_err(|_| Error::EncryptError)?
                .into(),
            PacketCipher::Aes256(c) => c
                .encrypt_in_place_detached((&nonce).into(), header, payload)
                .map_err(|_| Error::EncryptError)?
                .into(),
            PacketCipher::ChaCha20(c) => c
                .encrypt_in_place_detached((&nonce).into(), header, payload)
                .map_err(|_| Error::EncryptError)?
                .into(),
        };
        Ok(quic::Tag::from(&tag_bytes[..]))
    }

    fn decrypt_with_nonce<'a>(
        &self,
        nonce: [u8; 12],
        header: &[u8],
        payload: &'a mut [u8],
    ) -> Result<&'a [u8], Error> {
        if payload.len() < TAG_LEN {
            return Err(Error::DecryptError);
        }
        let plain_len = payload.len() - TAG_LEN;
        let (plain, tag_slice) = payload.split_at_mut(plain_len);
        let tag_arr: [u8; TAG_LEN] = tag_slice.try_into().map_err(|_| Error::DecryptError)?;

        match &self.cipher {
            PacketCipher::Aes128(c) => c
                .decrypt_in_place_detached((&nonce).into(), header, plain, (&tag_arr).into())
                .map_err(|_| Error::DecryptError)?,
            PacketCipher::Aes256(c) => c
                .decrypt_in_place_detached((&nonce).into(), header, plain, (&tag_arr).into())
                .map_err(|_| Error::DecryptError)?,
            PacketCipher::ChaCha20(c) => c
                .decrypt_in_place_detached((&nonce).into(), header, plain, (&tag_arr).into())
                .map_err(|_| Error::DecryptError)?,
        }

        Ok(&payload[..plain_len])
    }
}

impl quic::PacketKey for PureRustPacketKey {
    fn encrypt_in_place(
        &self,
        packet_number: u64,
        header: &[u8],
        payload: &mut [u8],
    ) -> Result<quic::Tag, Error> {
        let nonce = Nonce::new(&self.iv, packet_number).0;
        self.encrypt_with_nonce(nonce, header, payload)
    }

    fn encrypt_in_place_for_path(
        &self,
        path_id: u32,
        packet_number: u64,
        header: &[u8],
        payload: &mut [u8],
    ) -> Result<quic::Tag, Error> {
        let nonce = Nonce::for_path(path_id, &self.iv, packet_number).0;
        self.encrypt_with_nonce(nonce, header, payload)
    }

    fn decrypt_in_place<'a>(
        &self,
        packet_number: u64,
        header: &[u8],
        payload: &'a mut [u8],
    ) -> Result<&'a [u8], Error> {
        let nonce = Nonce::new(&self.iv, packet_number).0;
        self.decrypt_with_nonce(nonce, header, payload)
    }

    fn decrypt_in_place_for_path<'a>(
        &self,
        path_id: u32,
        packet_number: u64,
        header: &[u8],
        payload: &'a mut [u8],
    ) -> Result<&'a [u8], Error> {
        let nonce = Nonce::for_path(path_id, &self.iv, packet_number).0;
        self.decrypt_with_nonce(nonce, header, payload)
    }

    fn tag_len(&self) -> usize {
        TAG_LEN
    }

    fn confidentiality_limit(&self) -> u64 {
        self.confidentiality_limit
    }

    fn integrity_limit(&self) -> u64 {
        self.integrity_limit
    }
}

enum HeaderCipher {
    Aes128(Aes128),
    Aes256(Aes256),
    ChaCha20([u8; 32]),
}

struct PureRustHeaderProtectionKey(HeaderCipher);

impl PureRustHeaderProtectionKey {
    fn new_mask(&self, sample: &[u8]) -> Result<[u8; 5], Error> {
        if sample.len() != SAMPLE_LEN {
            return Err(Error::General("sample of invalid length".into()));
        }
        let mut mask = [0u8; 5];
        match &self.0 {
            HeaderCipher::Aes128(cipher) => {
                let mut block = aes::Block::clone_from_slice(sample);
                cipher.encrypt_block(&mut block);
                mask.copy_from_slice(&block[..5]);
            }
            HeaderCipher::Aes256(cipher) => {
                let mut block = aes::Block::clone_from_slice(sample);
                cipher.encrypt_block(&mut block);
                mask.copy_from_slice(&block[..5]);
            }
            HeaderCipher::ChaCha20(key) => {
                let counter = u32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]);
                let nonce = &sample[4..16];
                let mut cipher = ChaCha20::new(key.into(), nonce.into());
                cipher.seek(u64::from(counter) * 64);
                cipher.apply_keystream(&mut mask);
            }
        }
        Ok(mask)
    }

    fn xor_in_place(
        &self,
        sample: &[u8],
        first: &mut u8,
        packet_number: &mut [u8],
        masked: bool,
    ) -> Result<(), Error> {
        let mask = self.new_mask(sample)?;
        let (first_mask, pn_mask) = (mask[0], &mask[1..]);

        if packet_number.len() > pn_mask.len() {
            return Err(Error::General("packet number too long".into()));
        }

        const LONG_HEADER_FORM: u8 = 0x80;
        let bits = if *first & LONG_HEADER_FORM == LONG_HEADER_FORM {
            0x0f
        } else {
            0x1f
        };

        let first_plain = if masked {
            *first ^ (first_mask & bits)
        } else {
            *first
        };
        let pn_len = (first_plain & 0x03) as usize + 1;

        *first ^= first_mask & bits;
        for (dst, m) in packet_number.iter_mut().zip(pn_mask).take(pn_len) {
            *dst ^= m;
        }
        Ok(())
    }
}

impl quic::HeaderProtectionKey for PureRustHeaderProtectionKey {
    fn encrypt_in_place(
        &self,
        sample: &[u8],
        first: &mut u8,
        packet_number: &mut [u8],
    ) -> Result<(), Error> {
        self.xor_in_place(sample, first, packet_number, false)
    }

    fn decrypt_in_place(
        &self,
        sample: &[u8],
        first: &mut u8,
        packet_number: &mut [u8],
    ) -> Result<(), Error> {
        self.xor_in_place(sample, first, packet_number, true)
    }

    fn sample_len(&self) -> usize {
        SAMPLE_LEN
    }
}
