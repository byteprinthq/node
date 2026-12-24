//! The program makes its own certificate, once. The panel learned the key at pairing and accepts no other,
//! so no authority and no name are needed, and nobody in between can read along.
use crate::problem::{Result, problem};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::{
    digest,
    rand::SystemRandom,
    signature::{ECDSA_P384_SHA384_ASN1_SIGNING, EcdsaKeyPair},
};
use rustls::{
    ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, pem::PemObject},
};
use std::{io::Write, os::unix::fs::OpenOptionsExt, path::Path, sync::Arc};

pub struct Identity {
    key: PrivatePkcs8KeyDer<'static>,
    certificate: CertificateDer<'static>,
    /// SHA-256 of the public key, as curl and HPKP write it.
    pub pin: String,
    public: String,
}

impl Identity {
    pub fn open_or_make(state: &Path) -> Result<Self> {
        let path = state.join("tls.key");
        let failed = |error: &dyn std::fmt::Display| problem("config", format!("{}: {error}", path.display()));
        let pair = match std::fs::read_to_string(&path) {
            Ok(text) => rcgen::KeyPair::from_pem(&text).map_err(|error| failed(&error))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let pair = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P384_SHA384).map_err(|error| failed(&error))?;
                let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path)?;
                file.write_all(pair.serialize_pem().as_bytes())?;
                pair
            }
            Err(error) => return Err(failed(&error)),
        };
        let mut about = rcgen::CertificateParams::new(vec!["byteprint-node".to_owned()]).map_err(|error| failed(&error))?;
        about.not_after = rcgen::date_time_ymd(2100, 1, 1);
        let certificate = about.self_signed(&pair).map_err(|error| failed(&error))?;
        let public = rcgen::PublicKeyData::subject_public_key_info(&pair);
        let pin = STANDARD.encode(digest::digest(&digest::SHA256, &public));
        let key = PrivatePkcs8KeyDer::from_pem_slice(pair.serialize_pem().as_bytes()).map_err(|error| failed(&error))?;
        Ok(Self { key, certificate: certificate.der().clone(), pin, public: STANDARD.encode(public) })
    }

    /// The public key, as the panel can compare it with the pin.
    pub fn public(&self) -> &str {
        &self.public
    }

    /// ECDSA over SHA-384, for questions this program asks the panel.
    pub fn sign(&self, bytes: &[u8]) -> Result<String> {
        let failed = |_| problem("inside", "The key cannot sign.");
        let random = SystemRandom::new();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P384_SHA384_ASN1_SIGNING, self.key.secret_pkcs8_der(), &random).map_err(|_| failed(ring::error::Unspecified))?;
        Ok(STANDARD.encode(pair.sign(&random, bytes).map_err(failed)?))
    }

    pub fn server(&self) -> Result<Arc<ServerConfig>> {
        let mut config = ServerConfig::builder_with_provider(crate::client::cryptography())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(|error| problem("config", error.to_string()))?
            .with_no_client_auth()
            .with_single_cert(vec![self.certificate.clone()], PrivateKeyDer::Pkcs8(self.key.clone_key()))
            .map_err(|error| problem("config", error.to_string()))?;
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Arc::new(config))
    }
}
