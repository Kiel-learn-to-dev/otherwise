use otherwise::profile::HostProfile;
use std::{
    io::{Read, Write},
    time::Duration,
};

#[test]
#[ignore = "started by isolated_profile"]
fn save_test_profile() {
    let dir = std::env::var_os("OTHERWISE_FIXTURE_DIR").unwrap();
    let cookie = std::env::var("OTHERWISE_FIXTURE_COOKIE")
        .unwrap_or_else(|_| "a=fake; Max-Age=3600; Secure".into());
    let profile = HostProfile::open(std::path::Path::new(&dir)).unwrap();
    let broker = otherwise_net::Broker::new();
    broker
        .script_cookie("https://127.0.0.1:4567/", Some(&cookie))
        .unwrap();
    assert!(otherwise::renderer::install_broker(broker));
    profile.finish().unwrap();
}

#[test]
#[ignore = "started in disposable AppContainer"]
fn denied_profile() {
    let mut path = String::new();
    std::io::stdin().read_to_string(&mut path).unwrap();
    assert_eq!(
        std::fs::read(path).unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
}

#[test]
fn isolated_profile() {
    let temp = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let exe = std::env::current_exe().unwrap();
    for (dir, cookie) in [
        (temp.path(), "a=fake; Max-Age=3600; Secure"),
        (other.path(), "b=second; Max-Age=3600; Secure"),
    ] {
        let result = std::process::Command::new(&exe)
            .env("OTHERWISE_FIXTURE_DIR", dir)
            .env("OTHERWISE_FIXTURE_COOKIE", cookie)
            .args(["--ignored", "--exact", "save_test_profile"])
            .output()
            .unwrap();
        assert!(result.status.success());
    }
    let mut child = winsandbox::launch(&exe, "--ignored --exact denied_profile").unwrap();
    write!(
        child.stdin.take().unwrap(),
        "{}",
        temp.path().join("Profile-v1/state.bin").display()
    )
    .unwrap();
    assert_eq!(child.wait(Duration::from_secs(8)).unwrap(), Some(0));
    let profile = winprofile::Profile::open(temp.path()).unwrap();
    assert!(winprofile::Profile::open(temp.path()).is_err());
    let (broker, _) = otherwise::profile::load(&profile).unwrap().unwrap();
    assert_eq!(
        broker
            .script_cookie("https://127.0.0.1:4567/", None)
            .unwrap()
            .as_deref(),
        Some("a=fake")
    );
    let second = winprofile::Profile::open(other.path()).unwrap();
    let (second_broker, _) = otherwise::profile::load(&second).unwrap().unwrap();
    assert_eq!(
        second_broker
            .script_cookie("https://127.0.0.1:4567/", None)
            .unwrap()
            .as_deref(),
        Some("b=second")
    );
}
