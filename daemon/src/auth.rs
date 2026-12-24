//! Every request carries a token the panel signed for exactly this request: this node, this action, this server,
//! these bytes, for one minute, once. The node only has the public half of the key, so nothing on it can sign.
use crate::problem::{Problem, Result, problem};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::{digest, signature};
use serde::Deserialize;
use std::{collections::HashMap, sync::Mutex};

/// A token may live this long at most, whatever it says.
const LONGEST: u64 = 60;
/// Clocks of two machines are never quite the same.
const SKEW: u64 = 20;
/// Used tokens are remembered this much longer than they are good for, in case the clock is set back meanwhile.
const LONGER: u64 = 3600;
const SCOPE: &str = "byteprint-node/1";
const HEADER: &[u8] = br#"{"alg":"EdDSA","typ":"JWT"}"#;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claims {
    aud: String,
    scope: String,
    iat: u64,
    exp: u64,
    jti: String,
    /// The action, the same as the path.
    act: String,
    /// The server, if the action is about one.
    pub srv: Option<String>,
    /// SHA-256 of the body, base64url.
    sum: String,
    /// The person, for the log.
    #[serde(default)]
    pub usr: Option<String>,
}

pub struct Gate {
    audience: String,
    key: Vec<u8>,
    started: u64,
    used: Mutex<HashMap<String, u64>>,
}

impl Claims {
    fn is_fresh(&self, now: u64) -> Result<()> {
        if self.iat > now + SKEW || self.exp + SKEW < now { Err(refuse("Too old, or the clocks of panel and node differ.")) } else { Ok(()) }
    }
}

fn refuse(text: &str) -> Problem {
    problem("not_signed", text)
}

/// A UUID as the panel writes them. It becomes the name of a folder, so nothing else gets through.
pub fn is_uuid(text: &str) -> bool {
    text.len() == 36 && text.bytes().enumerate().all(|(at, byte)| if matches!(at, 8 | 13 | 18 | 23) { byte == b'-' } else { matches!(byte, b'0'..=b'9' | b'a'..=b'f') })
}

impl Gate {
    pub fn new(node: &str, key: Vec<u8>, now: u64) -> Self {
        Self { audience: node.to_owned(), key, started: now, used: Mutex::new(HashMap::new()) }
    }

    /// Before the body is read: is the token genuine, fresh and meant for this action?
    pub fn check(&self, token: &str, action: &str, now: u64) -> Result<Claims> {
        let (signed, signature) = token.rsplit_once('.').ok_or_else(|| refuse("No token."))?;
        let (header, payload) = signed.split_once('.').ok_or_else(|| refuse("No token."))?;
        let decode = |text: &str| URL_SAFE_NO_PAD.decode(text).map_err(|_| refuse("Not a token."));
        // One kind of signature and one header: there is nothing to choose.
        if decode(header)? != HEADER {
            return Err(refuse("Another kind of token."));
        }
        signature::UnparsedPublicKey::new(&signature::ED25519, &self.key)
            .verify(signed.as_bytes(), &decode(signature)?)
            .map_err(|_| refuse("The signature does not fit. Connect this node again if the panel was set up anew."))?;
        let claims: Claims = serde_json::from_slice(&decode(payload)?).map_err(|_| refuse("Unknown claims."))?;
        if claims.scope != SCOPE || claims.aud != self.audience {
            return Err(refuse("Meant for something else."));
        }
        if claims.act != action {
            return Err(refuse("Signed for another action."));
        }
        if claims.exp <= claims.iat || claims.exp - claims.iat > LONGEST {
            return Err(refuse("Unknown claims."));
        }
        claims.is_fresh(now)?;
        // Used tokens are only remembered while the program runs, so older ones do not count after a start.
        if claims.iat < self.started {
            return Err(refuse("From before the program started."));
        }
        if claims.jti.len() < 16 || claims.jti.len() > 64 {
            return Err(refuse("Unknown claims."));
        }
        if claims.srv.as_deref().is_some_and(|server| !is_uuid(server)) {
            return Err(refuse("Not a server."));
        }
        Ok(claims)
    }

    /// With the body: is it the one that was signed, and is this the first time? The body may have come slowly, so the time
    /// counts once more: a token that is no longer good is not used, and one that is still good is still remembered.
    pub fn take(&self, claims: &Claims, body: &[u8], now: u64) -> Result<()> {
        claims.is_fresh(now)?;
        let sum = digest::digest(&digest::SHA256, body);
        if URL_SAFE_NO_PAD.encode(sum) != claims.sum {
            return Err(refuse("Signed for another request."));
        }
        let mut used = self.used.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        used.retain(|_, until| *until >= now);
        if used.insert(claims.jti.clone(), claims.exp + SKEW + LONGER).is_some() {
            return Err(refuse("Used before."));
        }
        Ok(())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    const NODE: &str = "0b0a0a0a-1111-4222-8333-444455556666";
    const SERVER: &str = "438a9b95-a9b8-44fb-ae8b-c85800a4b0d0";

    pub fn pair() -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap()
    }

    pub fn sign(key: &Ed25519KeyPair, header: &[u8], claims: &serde_json::Value) -> String {
        let signed = format!("{}.{}", URL_SAFE_NO_PAD.encode(header), URL_SAFE_NO_PAD.encode(claims.to_string()));
        format!("{signed}.{}", URL_SAFE_NO_PAD.encode(key.sign(signed.as_bytes())))
    }

    fn claims(body: &[u8]) -> serde_json::Value {
        serde_json::json!({ "aud": NODE, "scope": SCOPE, "iat": 1000, "exp": 1030, "jti": "0123456789abcdef", "act": "search", "srv": SERVER, "sum": URL_SAFE_NO_PAD.encode(digest::digest(&digest::SHA256, body)) })
    }

    fn gate() -> Gate {
        Gate::new(NODE, pair().public_key().as_ref().to_vec(), 900)
    }

    #[test]
    fn a_good_token_works_once() {
        let gate = gate();
        let token = sign(&pair(), HEADER, &claims(b"{}"));
        let read = gate.check(&token, "search", 1001).unwrap();
        assert_eq!(read.srv.as_deref(), Some(SERVER));
        assert!(gate.take(&read, b"{ }", 1001).is_err(), "another body");
        gate.take(&read, b"{}", 1001).unwrap();
        assert_eq!(gate.take(&read, b"{}", 1001).unwrap_err().text, "Used before.");
        assert_eq!(gate.take(&read, b"{}", 1050).unwrap_err().text, "Used before.", "remembered as long as it is valid");
    }

    #[test]
    fn everything_else_is_refused() {
        let gate = gate();
        let other = Ed25519KeyPair::from_seed_unchecked(&[8; 32]).unwrap();
        assert!(gate.check(&sign(&other, HEADER, &claims(b"")), "search", 1001).is_err(), "another key");
        assert!(gate.check(&sign(&pair(), br#"{"alg":"none","typ":"JWT"}"#, &claims(b"")), "search", 1001).is_err(), "another header");
        assert!(gate.check(&sign(&pair(), HEADER, &claims(b"")), "sizes", 1001).is_err(), "another action");
        for (name, change) in [
            ("aud", serde_json::json!("9b0a0a0a-1111-4222-8333-444455556666")),
            ("scope", serde_json::json!("websocket")),
            ("exp", serde_json::json!(2000)),
            ("exp", serde_json::json!(1000)),
            ("iat", serde_json::json!(1029 + SKEW)),
            ("jti", serde_json::json!("short")),
            ("srv", serde_json::json!("../../etc")),
            ("srv", serde_json::json!("438A9B95-a9b8-44fb-ae8b-c85800a4b0d0")),
            ("admin", serde_json::json!(true)),
        ] {
            let mut wrong = claims(b"");
            wrong[name] = change;
            assert!(gate.check(&sign(&pair(), HEADER, &wrong), "search", 1001).is_err(), "{name}");
        }
        let good = sign(&pair(), HEADER, &claims(b""));
        assert!(gate.check(&good, "search", 1031 + SKEW).is_err(), "too old");
        assert!(gate.check(&good[..good.len() - 2], "search", 1001).is_err(), "cut");
        assert!(gate.check("", "search", 1001).is_err());
        assert!(gate.check("a.b.c", "search", 1001).is_err());
        // A body that comes late, and a clock that is set back.
        let gate = Gate::new(NODE, pair().public_key().as_ref().to_vec(), 900);
        let slow = gate.check(&good, "search", 1030 + SKEW).unwrap();
        assert!(gate.take(&slow, b"", 1031 + SKEW).is_err(), "too old when the body was there");
        let (one, two) = (gate.check(&good, "search", 1030 + SKEW).unwrap(), gate.check(&good, "search", 1030 + SKEW).unwrap());
        gate.take(&one, b"", 1030 + SKEW).unwrap();
        let other = sign(&pair(), HEADER, &{ let mut other = claims(b""); other["jti"] = serde_json::json!("another-one-of-them"); other["iat"] = serde_json::json!(1040); other["exp"] = serde_json::json!(1080); other });
        gate.take(&gate.check(&other, "search", 1055 + SKEW).unwrap(), b"", 1055 + SKEW).unwrap();
        assert!(gate.take(&two, b"", 1030 + SKEW).is_err(), "remembered while a clock may go back");
        let restarted = Gate::new(NODE, pair().public_key().as_ref().to_vec(), 1001);
        assert!(restarted.check(&good, "search", 1001).is_err(), "before the start");
    }
}
