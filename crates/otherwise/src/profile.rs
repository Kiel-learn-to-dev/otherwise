use crate::storage::Storage;
use otherwise_net::{Broker, CookieRecord};
use std::io::{self, ErrorKind::InvalidData};
use zeroize::Zeroizing;

type Snapshot = (u8, Vec<CookieRecord>, Vec<(String, crate::storage::Area)>);
pub fn encode(broker: &Broker, db: &Storage) -> io::Result<Zeroizing<Vec<u8>>> {
    let data: Snapshot = (
        1,
        broker.persistent_cookies().map_err(|_| InvalidData)?,
        db.persistent(),
    );
    let mut bytes = Zeroizing::new(Vec::new());
    serde_json::to_writer(&mut *bytes, &data).map_err(|_| InvalidData)?;
    Ok(bytes)
}
pub fn load(profile: &winprofile::Profile) -> io::Result<Option<(Broker, Storage)>> {
    profile.read()?.map(|bytes| decode(&bytes)).transpose()
}

pub fn decode(data: &[u8]) -> io::Result<(Broker, Storage)> {
    let (version, cookies, areas): Snapshot =
        serde_json::from_slice(data).map_err(|_| InvalidData)?;
    if version != 1 || areas.len() > 128 {
        return Err(InvalidData.into());
    }
    let broker = Broker::new();
    broker.restore_cookies(cookies).map_err(|_| InvalidData)?;
    let mut db = Storage::default();
    for (origin, entries) in areas {
        if otherwise_net::local_origin(&origin).as_deref() != Some(&origin) || entries.len() > 1024
        {
            return Err(InvalidData.into());
        }
        for (k, v) in entries {
            db.apply(&origin, 0, 0, 1, &k, &v)
                .map_err(|_| InvalidData)?;
        }
    }
    Ok((broker, db))
}
pub struct HostProfile(winprofile::Profile);
impl HostProfile {
    pub fn open(parent: &std::path::Path) -> io::Result<Self> {
        let profile = winprofile::Profile::open(parent)?;
        if let Some((broker, storage)) = load(&profile)? {
            let mut state = crate::storage::STORE.lock().map_err(|_| InvalidData)?;
            if !crate::renderer::install_broker(crate::renderer::configure_filters(broker)) {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            *state = storage;
        }
        Ok(Self(profile))
    }
    pub fn finish(self) -> io::Result<()> {
        let Some(broker) = crate::renderer::BROKER.get() else {
            return Ok(());
        };
        let bytes = {
            let state = crate::storage::STORE.lock().map_err(|_| InvalidData)?;
            encode(broker, &state)?
        };
        self.0.save(&bytes)
    }
}

#[test]
fn restore_after_logout() {
    let broker = otherwise_net::Broker::new();
    let base = "https://127.0.0.1:4443/";
    let origin = "https://127.0.0.1:4443";
    broker.script_cookie(base, Some("session=tmp")).unwrap();
    broker
        .script_cookie(base, Some("persistent=mock; Max-Age=3600; Secure"))
        .unwrap();
    let mut db = Storage::default();
    db.apply(origin, 7, 0, 1, "keep", "yes").unwrap();
    db.apply(origin, 7, 1, 1, "discard", "yes").unwrap();
    let data = encode(&broker, &db).unwrap();
    let (next, mut db) = decode(&data).unwrap();
    assert!(next.script_cookie(base, None).unwrap().as_deref() == Some("persistent=mock"));
    assert_eq!(db.apply(origin, 7, 1, 0, "discard", "").unwrap(), None);
    assert_eq!(
        db.apply(origin, 8, 0, 0, "keep", "").unwrap(),
        Some("yes".into())
    );
    next.script_cookie(base, Some("persistent=x; Max-Age=0; Secure"))
        .unwrap();
    db.apply(origin, 7, 0, 3, "", "").unwrap();
    let (empty, mut db) = decode(&encode(&next, &db).unwrap()).unwrap();
    assert!(empty.script_cookie(base, None).unwrap().unwrap().is_empty());
    assert_eq!(db.apply(origin, 7, 0, 4, "", "").unwrap(), Some("0".into()));
    assert!(decode(&data[..data.len() / 2]).is_err());
    assert!(decode(br#"[2,[],[]]"#).is_err());
}
