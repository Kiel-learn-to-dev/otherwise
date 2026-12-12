use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::Arc,
    thread,
};
use ureq::tls::{Certificate, RootCerts};

fn request(name: &str, expired: bool, trusted: bool) -> Result<Page, Error> {
    let key = rcgen::KeyPair::generate().unwrap();
    let mut params = rcgen::CertificateParams::new(vec![name.to_owned()]).unwrap();
    if expired {
        params.not_after = rcgen::date_time_ymd(2005, 1, 1);
    }
    let cert = params.self_signed(&key).unwrap();
    let broker = if trusted {
        Broker::with_roots(RootCerts::Specific(Arc::new(vec![
            Certificate::from_der(cert.der()).to_owned(),
        ])))
    } else {
        Broker::new()
    };
    let config = rustls::ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![cert.der().clone()],
            rustls::pki_types::PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
        )
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        let connection = rustls::ServerConnection::new(Arc::new(config)).unwrap();
        let mut stream = rustls::StreamOwned::new(connection, socket);
        if let Ok(1..) = stream.read(&mut [0; 2048]) {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .unwrap();
            stream.flush().unwrap();
        }
    });
    let result = broker.get(&format!("https://{addr}/?token=private-value"));
    server.join().unwrap();
    assert!(!format!("{result:?}").contains("private-value"));
    result
}
#[test]
fn matching_name() {
    assert_eq!(request("127.0.0.1", false, true).unwrap().html, "ok");
}
#[test]
fn wrong_name() {
    assert_eq!(
        request("wrong.invalid", false, true).unwrap_err(),
        Error::Tls
    );
}
#[test]
fn expired() {
    assert_eq!(request("127.0.0.1", true, true).unwrap_err(), Error::Tls);
}
#[test]
fn untrusted() {
    assert_eq!(request("127.0.0.1", false, false).unwrap_err(), Error::Tls);
}
