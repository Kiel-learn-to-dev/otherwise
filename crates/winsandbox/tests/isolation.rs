use std::{
    fs,
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    process::Command,
    time::Duration,
};

#[test]
fn control_child() {}

#[test]
#[ignore = "run by isolation test inside AppContainer"]
fn probe() {
    let mut request = String::new();
    io::stdin().read_to_string(&mut request).unwrap();
    let (addr, path) = request.split_once('\n').unwrap();
    let file = fs::read(path).unwrap_err();
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "control_child"])
        .status()
        .unwrap_err();
    let network =
        TcpStream::connect_timeout(&addr.parse().unwrap(), Duration::from_secs(2)).unwrap_err();
    println!(
        "denials {:?} {:?} {:?}",
        file.raw_os_error(),
        child.raw_os_error(),
        network.raw_os_error()
    );
    assert_eq!(file.raw_os_error(), Some(5));
    assert!(matches!(child.raw_os_error(), Some(5 | 367 | 1260)));
    assert!(matches!(
        network.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::TimedOut
    ));
}

#[test]
fn isolation() {
    let exe = std::env::current_exe().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let _connection = TcpStream::connect(addr).unwrap();
    listener.accept().unwrap();
    assert!(
        Command::new(&exe)
            .args(["--exact", "control_child"])
            .output()
            .unwrap()
            .status
            .success()
    );
    let file = std::env::temp_dir().join(format!("otherwise-{}-private.txt", std::process::id()));
    let mut f = fs::File::create_new(&file).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _cleanup = Cleanup(file.clone());
    f.write_all(b"fixture").unwrap();
    drop(f);
    assert_eq!(fs::read(&file).unwrap(), b"fixture");
    let mut child = winsandbox::launch(&exe, "--ignored --exact probe --nocapture").unwrap();
    write!(child.stdin.take().unwrap(), "{addr}\n{}", file.display()).unwrap();
    let status = child.wait(Duration::from_secs(8)).unwrap();
    assert!(status.is_some());
    let mut output = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut output)
        .unwrap();
    assert_eq!(status, Some(0), "{output}");
    assert!(output.contains("denials"), "{output}");
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    let _after = TcpStream::connect(addr).unwrap();
    listener.accept().unwrap();
}
