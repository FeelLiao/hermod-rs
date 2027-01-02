//! WSS-only service settings. The service signing key is separate from the
//! edge TLS key. Forwarded client addresses require explicit proxy trust.
use super::WsStream;
use crate::signal::service::{Query, Reply};
use futures_util::{SinkExt, StreamExt};
use p256::{ecdsa::SigningKey, pkcs8::DecodePrivateKey};
use std::{
    io,
    net::{IpAddr, SocketAddr},
    path::Path,
    str::FromStr,
};
use tokio_tungstenite::tungstenite::Message;

#[derive(Clone, Debug)]
pub struct TrustedProxy {
    network: IpAddr,
    bits: u32,
}
impl FromStr for TrustedProxy {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, String> {
        let (address, length) = value
            .split_once('/')
            .map_or((value, None), |(ip, bits)| (ip, Some(bits)));
        let network = address
            .parse::<IpAddr>()
            .map_err(|_| "invalid trusted proxy IP")?
            .to_canonical();
        let max = if network.is_ipv4() { 32 } else { 128 };
        let bits = length
            .map_or(Ok(max), str::parse)
            .map_err(|_| "invalid proxy prefix")?;
        if bits == 0 || bits > max {
            return Err("invalid trusted proxy prefix".into());
        }
        Ok(Self { network, bits })
    }
}
impl TrustedProxy {
    fn contains(&self, ip: IpAddr) -> bool {
        match (self.network, ip.to_canonical()) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => {
                (net.to_bits() ^ ip.to_bits()).leading_zeros() >= self.bits
            }
            (IpAddr::V6(net), IpAddr::V6(ip)) => {
                (net.to_bits() ^ ip.to_bits()).leading_zeros() >= self.bits
            }
            _ => false,
        }
    }
}

pub struct ServiceOptions {
    name: String,
    key: SigningKey,
    proxies: Vec<TrustedProxy>,
}
impl ServiceOptions {
    /// Use a persistent key for deployments. A supplied key must already exist.
    pub fn load(
        dir: &Path,
        key_file: Option<&Path>,
        name: String,
        proxies: Vec<TrustedProxy>,
    ) -> io::Result<Self> {
        use std::io::Write;
        if name.is_empty() || name.len() > 96 || name.chars().any(char::is_control) {
            return Err(io::Error::other("invalid service name"));
        }
        let path = dir.join("service-key.der");
        if key_file.is_none() && !path.try_exists()? {
            std::fs::create_dir_all(dir)?;
            let mut temp = tempfile::NamedTempFile::new_in(dir)?;
            let pair = rcgen::KeyPair::generate().map_err(io::Error::other)?;
            temp.write_all(&pair.serialize_der())?;
            temp.as_file().sync_all()?;
            temp.persist_noclobber(&path).map_err(|e| e.error)?;
        }
        let der = std::fs::read(key_file.unwrap_or(&path))?;
        let key = SigningKey::from_pkcs8_der(&der)
            .map_err(|_| io::Error::other("expected a P-256 service key (PKCS#8 DER)"))?;
        Ok(Self { name, key, proxies })
    }

    pub fn fingerprint(&self) -> io::Result<String> {
        use p256::pkcs8::EncodePublicKey;
        use sha2::{Digest, Sha256};
        let der = self
            .key
            .verifying_key()
            .to_public_key_der()
            .map_err(io::Error::other)?;
        Ok(crate::transfer::hex(&Sha256::digest(der.as_bytes())))
    }

    pub(super) fn ephemeral() -> io::Result<Self> {
        let pair = rcgen::KeyPair::generate().map_err(io::Error::other)?;
        let key = SigningKey::from_pkcs8_der(&pair.serialize_der()).map_err(io::Error::other)?;
        Ok(Self {
            name: "Hermod".into(),
            key,
            proxies: vec![],
        })
    }

    pub(super) fn client_addr(
        &self,
        peer: SocketAddr,
        forwarded: Option<IpAddr>,
    ) -> Option<SocketAddr> {
        let peer = crate::transport::network::canonical(peer);
        if !self.proxies.iter().any(|proxy| proxy.contains(peer.ip())) {
            return Some(peer);
        }
        let ip = forwarded?.to_canonical();
        if ip.is_unspecified() || ip.is_multicast() {
            return None;
        }
        Some(SocketAddr::new(ip, peer.port()))
    }
    /// A probe ends here. No device registration or channel allocation occurs.
    pub(super) async fn identify(&self, ws: &mut WsStream, path: &str, host: &str) -> Option<bool> {
        let Message::Text(text) = ws.next().await?.ok()? else {
            return None;
        };
        if text.len() > 2048 {
            return None;
        }
        let q: Query = serde_json::from_str(&text).ok()?;
        if !q.valid(path, host) {
            return None;
        }
        let reply = Reply::signed(&q, &self.key, &self.name).ok()?;
        ws.send(Message::text(serde_json::to_string(&reply).ok()?))
            .await
            .ok()?;
        Some(!q.probe())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trusted_proxy_headers_are_scoped_and_never_used_as_peer_candidates() {
        let mut service = ServiceOptions::ephemeral().unwrap();
        let client = "2001:db8::a".parse().unwrap();
        let proxy = "192.0.2.7:443".parse().unwrap();
        assert_eq!(service.client_addr(proxy, Some(client)), Some(proxy));
        service.proxies.push("192.0.2.0/24".parse().unwrap());
        assert_eq!(service.client_addr(proxy, None), None);
        assert_eq!(
            service.client_addr(proxy, Some(client)).unwrap().ip(),
            client
        );
        let other = "192.0.3.1:443".parse().unwrap();
        assert_eq!(service.client_addr(other, Some(client)), Some(other));
        assert!("::/0".parse::<TrustedProxy>().is_err());
    }

    #[test]
    fn service_key_is_persistent_and_distinct_from_tls() {
        let dir = tempfile::tempdir().unwrap();
        let first = ServiceOptions::load(dir.path(), None, "Hermod".into(), vec![])
            .unwrap()
            .fingerprint()
            .unwrap();
        let second = ServiceOptions::load(dir.path(), None, "Hermod".into(), vec![])
            .unwrap()
            .fingerprint()
            .unwrap();
        assert_eq!(first, second);
        let cert =
            crate::server::cert::ensure(dir.path(), crate::server::cert::CERT_AUTO_RENEW_THRESHOLD)
                .unwrap();
        assert_ne!(first, crate::transfer::hex(&cert.spki_fingerprint));
    }
}
