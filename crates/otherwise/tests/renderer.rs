use ipc::Document;
use otherwise::renderer::{Renderer, State};
use std::time::{Duration, Instant};
const DOC: Document = Document {
    tab: 1,
    id: 2,
    generation: 3,
};
fn launch() -> Renderer {
    Renderer::launch(env!("CARGO_BIN_EXE_otherwise").as_ref(), DOC).unwrap()
}
fn wait(r: &mut Renderer) -> State {
    let start = Instant::now();
    loop {
        let state = r.poll(DOC);
        if !matches!(state, State::Loading) {
            return state;
        }
        assert!(start.elapsed() < Duration::from_secs(6));
        std::thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn crash_is_local_and_retry_works() {
    let mut first = launch();
    let mut other = launch();
    assert!(matches!(wait(&mut first), State::Ready(..)));
    first.stop();
    assert_eq!(wait(&mut first), State::Failed);
    assert!(matches!(wait(&mut other), State::Ready(..)));
    let mut retry = launch();
    let State::Ready(title, body) = wait(&mut retry) else {
        panic!("retry failed")
    };
    assert_eq!(title, "Bến đò buổi sớm");
    assert!(body.contains("Sáu giờ"));
}
#[test]
fn stale_reply_is_discarded() {
    let mut r = launch();
    assert_eq!(
        r.poll(Document {
            generation: 4,
            ..DOC
        }),
        State::Discarded
    );
}
#[test]
fn repeated_teardown() {
    for _ in 0..100 {
        let mut r = launch();
        assert!(matches!(wait(&mut r), State::Ready(..)));
        r.stop();
        assert!(r.exited());
    }
}
