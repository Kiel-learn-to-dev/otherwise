use otherwise::tabs::Tab;
use std::time::{Duration,Instant};
#[test]
#[ignore="requires public network and a packaged renderer"]
fn public_rendering() {
 let mut jobs=vec![];
 for host in ["example.com","vnexpress.net","tuoitre.vn","www.google.com","www.youtube.com","music.youtube.com","vi.wikipedia.org"] {
 jobs.push(std::thread::spawn(move || {
 let start=Instant::now();
 let mut tab=Tab::default(); tab.navigate(host);
 let exe=std::env::current_dir().unwrap().join("../../dist/otherwise-win64/otherwise.exe");
 tab.start_navigation(&exe);
 let launch=start.elapsed();
 let mut ready=None;
 while start.elapsed()<Duration::from_secs(38) {
 if tab.poll() {ready=Some(start.elapsed());}
 tab.update_layout(1080.);
 if !tab.loading() && (tab.frame.is_some()||!matches!(tab.article,Some(otherwise::renderer::State::Ready(..)))){break}
 std::thread::sleep(Duration::from_millis(20));
 }
 let (h,b)=otherwise::content(&tab);
 let info=format!("{host} init={launch:?} ready={ready:?} total={:?} heading={:?} body={} links={} text={:?}",start.elapsed(),h.chars().take(36).collect::<String>(),b.len(),tab.links().len(),tab.frame.as_ref().map(|f|f.commands.iter().filter(|c|!c.text.is_empty()).count()));
 if host=="vnexpress.net" {
    if let Some(frame)=&tab.frame {eprintln!("controls {} last texts {:?}",frame.commands.iter().filter(|c|c.action>0).count(),frame.commands.iter().rev().filter(|c|c.action>0 && !c.text.is_empty()).take(6).map(|c|c.text.chars().take(60).collect::<String>()).collect::<Vec<_>>());}
    let command=tab.frame.as_ref().unwrap().commands.iter().find(|c|c.action>0 && c.text=="Thời sự").unwrap();
    tab.activate(command.action);
    while !tab.update_layout(1080.) {assert!(start.elapsed().as_secs()<40);std::thread::sleep(Duration::from_millis(16));}
    assert!(tab.page.address().starts_with("https://vnexpress.net/thoi-su"));
    tab.start_navigation(&exe);
    while tab.frame.is_none() && start.elapsed().as_secs()<50{
        tab.poll();tab.update_layout(1080.);
        std::thread::sleep(Duration::from_millis(16));
    }
    eprintln!("Thời sự text={:?}",tab.frame.as_ref().map(|f|f.commands.iter().filter(|c|!c.text.is_empty()).count()));
    assert!(tab.frame.is_some());
    tab.step(false);
    assert_eq!(tab.page.address(),"https://vnexpress.net/");
 }
 let stop=Instant::now();
 tab.navigate("about:blank");
 eprintln!("{info} stop={:?}",stop.elapsed());
 }));
 }
 for job in jobs {job.join().unwrap();}
}
