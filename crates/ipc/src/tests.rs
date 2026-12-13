use super::*;
const DOC: Document = Document {
    tab: 3,
    id: 8,
    generation: 2,
};
fn packet() -> Vec<u8> {
    let mut bytes = vec![];
    send(&mut bytes, DOC, Kind::Parse, b"test").unwrap();
    bytes
}
fn read(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    receive(&mut &bytes[..], DOC, Kind::Parse)
}
#[test]
fn valid() {
    assert_eq!(read(&packet()).unwrap(), b"test");
}
#[test]
fn stale() {
    let mut p = packet();
    p[21] ^= 1;
    assert_eq!(read(&p), Err(Error::Stale));
}
#[test]
fn wrong_owner() {
    for i in [5, 13] {
        let mut p = packet();
        p[i] ^= 1;
        assert_eq!(read(&p), Err(Error::Owner));
    }
}
#[test]
fn over_limit() {
    let mut p = packet();
    p[29..33].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(read(&p), Err(Error::Size));
    assert_eq!(
        send(&mut vec![], DOC, Kind::Parse, &vec![0; (1 << 20) + 1]),
        Err(Error::Size)
    );
}
#[test]
fn wrong_authority() {
    let mut p = packet();
    p[4] = Kind::Article as u8;
    assert_eq!(read(&p), Err(Error::Permission));
}
#[test]
fn truncated() {
    let p = packet();
    for end in 0..p.len() {
        assert_eq!(read(&p[..end]), Err(Error::Truncated));
    }
}
#[test]
fn bounded() {
    let (tx, _rx) = queue();
    tx.try_send(1).unwrap();
    assert!(matches!(
        tx.try_send(2),
        Err(std::sync::mpsc::TrySendError::Full(2))
    ));
}
#[test]
fn random_mutations() {
    let mut state = 42u32;
    for i in 0..10000 {
        let mut p = packet();
        for b in p.iter_mut().skip(i % 37) {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            *b = (state >> 24) as u8;
        }
        let _ = read(&p);
    }
}
#[test]
fn unknown_version_and_opcode() {
    let mut p = packet();
    p[3] = 0;
    assert_eq!(read(&p), Err(Error::Version));
    let mut p = packet();
    p[4] = 255;
    assert_eq!(read(&p), Err(Error::Permission));
}

#[test]
fn multiplexed_reply() {
    let mut stream = vec![];
    send(&mut stream, DOC, Kind::Viewport, &400f32.to_le_bytes()).unwrap();
    send_numbered(&mut stream, DOC, Kind::ModuleSource, 1, b"script").unwrap();
    let mut cursor = stream.as_slice();
    let allowed = [Kind::Viewport, Kind::ModuleSource];
    let (kind, bytes) = receive_allowed(&mut cursor, DOC, &allowed).unwrap();
    assert_eq!(
        (kind, bytes),
        (Kind::Viewport, 400f32.to_le_bytes().to_vec())
    );
    let (kind, data) = receive_allowed(&mut cursor, DOC, &allowed).unwrap();
    assert_eq!(kind, Kind::ModuleSource);
    assert_eq!(numbered(&data, 1).unwrap(), b"script");
    assert_eq!(numbered(&data, 2), Err(Error::Stale));
    assert_eq!(numbered(&[], 1), Err(Error::Truncated));
    assert_eq!(
        send_numbered(&mut vec![], DOC, Kind::ModuleRequest, 1, &[0; 2049]),
        Err(Error::Size)
    );
    assert_eq!(
        receive_allowed(&mut &stream[..], DOC, &[Kind::ModuleSource]),
        Err(Error::Permission)
    );
}

#[test]
fn storage_bounds() {
    let bytes = storage_packet(1, 1, "a\0b", "đò").unwrap();
    assert_eq!(storage_fields(&bytes).unwrap(), (1, 1, "a\0b", "đò"));
    assert!(storage_fields(&bytes[..4]).is_err());
    assert!(storage_packet(2, 0, "", "").is_err());
    assert!(storage_packet(0, 1, "", &"x".repeat(65537)).is_err());
}

#[test]
fn webauthn_bounds() {
    let mut stream = vec![];
    send_numbered(&mut stream, DOC, Kind::WebAuthnRequest, 1, b"{}").unwrap();
    let (kind, data) =
        receive_allowed(&mut stream.as_slice(), DOC, &[Kind::WebAuthnRequest]).unwrap();
    assert_eq!(kind, Kind::WebAuthnRequest);
    assert_eq!(numbered(&data, 1).unwrap(), b"{}");
    assert_eq!(
        send_numbered(&mut vec![], DOC, Kind::WebAuthnReply, 1, &[0; 16381]),
        Err(Error::Size)
    );
}
