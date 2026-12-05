//! Holds the authority to real HTTP-01 checks against a local server.

use aluxweb_acme::AcmeChallenge;
use aluxweb_acme::AcmeChallengeKind;
use aluxweb_acme::{AcmeCertificateAlg as _, AcmeKeyAlg as _, AcmeObtainExt as _, AcmePresentAlg};
use aluxweb_acme_ca::AcmeCa;
use aluxweb_acme_http::{AcmeClient, AcmeDirect, AcmeServer};
use aluxweb_acme_server::HttpEvidence;
use anyhow::{Result, anyhow, ensure};
use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

type Answers = Arc<Mutex<BTreeMap<String, String>>>;

/// Presents answers the way a proxy does: kept by token, served over HTTP by [`serve`].
struct Presenter(Answers);

impl AcmePresentAlg for Presenter {
    fn present(&mut self, challenge: &AcmeChallenge, answer: String) {
        self.0.lock().expect("answers").insert(challenge.token.clone(), answer);
    }
    fn withdraw(&mut self, challenge: &AcmeChallenge) {
        self.0.lock().expect("answers").remove(&challenge.token);
    }
}

/// Presents nothing, so no check finds an answer.
struct Silent;

impl AcmePresentAlg for Silent {
    fn present(&mut self, _: &AcmeChallenge, _: String) {}
    fn withdraw(&mut self, _: &AcmeChallenge) {}
}

/// Answers each challenge request with the answer kept for its token, or 404.
fn serve(listener: &TcpListener, answers: &Answers) {
    for mut stream in listener.incoming().flatten() {
        let mut line = String::new();
        if BufReader::new(&stream).read_line(&mut line).is_err() {
            continue;
        }
        let token = line.split_whitespace().nth(1).and_then(|path| path.strip_prefix("/.well-known/acme-challenge/"));
        let answer = token.and_then(|token| answers.lock().expect("answers").get(token).cloned());
        let response = match answer {
            Some(answer) => format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{answer}", answer.len()),
            None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_owned(),
        };
        let _ = stream.write_all(response.as_bytes());
    }
}

#[test]
fn the_authority_certifies_only_a_name_that_serves_its_answer_over_http() -> Result<()> {
    let answers = Answers::default();
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    let served = Arc::clone(&answers);
    thread::spawn(move || serve(&listener, &served));
    let evidence = HttpEvidence::new(Some(address), 80);
    let authority = AcmeCa::new("Test authority", &["localhost"], time::Duration::days(90), evidence)?;
    let base = "http://ca.localhost";
    let authority = Arc::new(AcmeServer::new(authority, base));
    let mut client = AcmeClient::new(AcmeDirect::new(Arc::clone(&authority), base)?, &authority.directory_url());
    let (account, key) = (client.key_new(), client.key_new());
    let names = ["app.localhost".to_owned()];
    let chain = client
        .acme_obtain(&mut Presenter(Arc::clone(&answers)), &account, &key, &names, AcmeChallengeKind::Http)
        .map_err(|error| anyhow!("{error}"))?;
    ensure!(client.certificate_names(&chain) == names, "the certificate names other names");
    ensure!(answers.lock().expect("answers").is_empty(), "an answer was left presented");
    let unserved =
        client.acme_obtain(&mut Silent, &account, &key, &["other.localhost".to_owned()], AcmeChallengeKind::Http);
    ensure!(unserved.is_err(), "a name serving no answer was certified");
    Ok(())
}
