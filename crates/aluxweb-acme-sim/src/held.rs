use aluxweb_acme::AcmeHeldAlg;
use std::collections::BTreeMap;

/// Holds certificates and their keys in memory, by name.
#[derive(Debug)]
pub struct SimHeld<Certificate, Key>(BTreeMap<String, (Certificate, Key)>);

impl<Certificate, Key> Default for SimHeld<Certificate, Key> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<Certificate, Key> AcmeHeldAlg for SimHeld<Certificate, Key>
where
    Certificate: Clone,
{
    type Certificate = Certificate;
    type Key = Key;

    fn held(&self, name: &str) -> Option<Certificate> {
        self.0.get(name).map(|(certificate, _)| certificate.clone())
    }
    fn hold(&mut self, name: &str, certificate: Certificate, key: Key) {
        self.0.insert(name.to_owned(), (certificate, key));
    }
}
