//! First frame on both WSS routes. This challenge authenticates the service
//! independently of edge certificate rotation. Device authentication follows.
use crate::signal::client::ProbeError;
use crate::transfer::hex;
use p256::{
    ecdsa::{
        Signature, SigningKey, VerifyingKey,
        signature::{Signer, Verifier},
    },
    pkcs8::{DecodePublicKey, EncodePublicKey},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const VERSION: u8 = 2;
const DOMAIN: &str = "hermod/server-info/v2";
const FEATURES: [&str; 2] = ["wait_v2", "peer_ready_v2"];

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Query {
    #[serde(rename = "type")]
    kind: String,
    request_id: String,
    versions: Vec<u8>,
    nonce: String,
    audience: String,
    path: String,
    probe: bool,
}
impl Query {
    pub fn new(audience: &str, path: &str, probe: bool) -> Result<Self, ProbeError> {
        let mut random = [0; 48];
        getrandom::fill(&mut random).map_err(|_| ProbeError::Identity)?;
        Ok(Self {
            kind: "server_info".into(),
            request_id: hex(&random[..16]),
            versions: vec![VERSION],
            nonce: hex(&random[16..]),
            audience: audience.into(),
            path: path.into(),
            probe,
        })
    }
    pub fn valid(&self, path: &str, host: &str) -> bool {
        self.kind == "server_info"
            && self.versions.contains(&VERSION)
            && self.path == path
            && self.audience.eq_ignore_ascii_case(host)
            && self.request_id.len() == 32
            && self.nonce.len() == 64
            && self
                .request_id
                .bytes()
                .chain(self.nonce.bytes())
                .all(|b| b.is_ascii_hexdigit())
    }
    pub fn probe(&self) -> bool {
        self.probe
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    #[serde(rename = "type")]
    kind: String,
    request_id: String,
    pub name: String,
    pub version: String,
    pub protocol: u8,
    features: Vec<String>,
    pub public_key: Vec<u8>,
    proof: Vec<u8>,
}

impl Reply {
    // Canonical serialization of typed fields only, with no map ordering.
    fn signed_bytes(&self, q: &Query) -> Result<Vec<u8>, ProbeError> {
        serde_json::to_vec(&(
            DOMAIN,
            q,
            &self.kind,
            &self.request_id,
            &self.name,
            &self.version,
            self.protocol,
            &self.features,
            &self.public_key,
        ))
        .map_err(|_| ProbeError::Protocol)
    }
    pub fn signed(q: &Query, key: &SigningKey, name: &str) -> Result<Self, ProbeError> {
        let mut reply = Self {
            kind: "server_info_result".into(),
            request_id: q.request_id.clone(),
            name: name.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            protocol: VERSION,
            features: FEATURES.iter().map(|s| s.to_string()).collect(),
            public_key: key
                .verifying_key()
                .to_public_key_der()
                .map_err(|_| ProbeError::Identity)?
                .as_bytes()
                .to_vec(),
            proof: Vec::new(),
        };
        let signature: Signature = key
            .try_sign(&reply.signed_bytes(q)?)
            .map_err(|_| ProbeError::Identity)?;
        reply.proof = signature.to_bytes().to_vec();
        Ok(reply)
    }
    pub fn verify(&self, q: &Query, required_spki: Option<&str>) -> Result<(), ProbeError> {
        if self.protocol != VERSION
            || self.kind != "server_info_result"
            || self.request_id != q.request_id
            || self.name.is_empty()
            || self.name.len() > 96
            || self.name.chars().any(char::is_control)
            || self.version.is_empty()
            || self.version.len() > 40
            || !self
                .version
                .bytes()
                .all(|x| x.is_ascii_alphanumeric() || b".+-".contains(&x))
            || !FEATURES
                .iter()
                .all(|feature| self.features.iter().any(|f| f == feature))
        {
            return Err(ProbeError::Protocol);
        }
        let fp = hex(&Sha256::digest(&self.public_key));
        if required_spki.is_some_and(|s| !fp.eq_ignore_ascii_case(s)) {
            return Err(ProbeError::Identity);
        }
        let public = VerifyingKey::from_public_key_der(&self.public_key)
            .map_err(|_| ProbeError::Identity)?;
        let signature = Signature::from_slice(&self.proof).map_err(|_| ProbeError::Identity)?;
        public
            .verify(&self.signed_bytes(q)?, &signature)
            .map_err(|_| ProbeError::Identity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn origin_key_survives_edge_rotation_and_binds_the_entire_challenge() {
        use p256::pkcs8::DecodePrivateKey;
        let dir = tempfile::tempdir().unwrap();
        let c =
            crate::server::cert::ensure(dir.path(), crate::server::cert::CERT_AUTO_RENEW_THRESHOLD)
                .unwrap();
        let key = SigningKey::from_pkcs8_der(&c.key_der).unwrap();
        let fp = hex(&c.spki_fingerprint);
        let mut q = Query::new("example.org", "/device", false).unwrap();
        assert!(q.valid("/device", "EXAMPLE.ORG"));
        assert!(!q.valid("/ws", "example.org"));
        let mut reply = Reply::signed(&q, &key, "Test").unwrap();
        reply.verify(&q, Some(&fp)).unwrap();
        assert_eq!(
            reply.verify(&q, Some(&"0".repeat(64))),
            Err(ProbeError::Identity)
        );
        assert!(
            reply
                .verify(
                    &Query::new("example.org", "/device", false).unwrap(),
                    Some(&fp)
                )
                .is_err()
        );
        q.path = "/ws".into();
        assert_eq!(reply.verify(&q, Some(&fp)), Err(ProbeError::Identity));
        q.path = "/device".into();
        reply.name = "Other".into();
        assert_eq!(reply.verify(&q, None), Err(ProbeError::Identity));
    }
}
