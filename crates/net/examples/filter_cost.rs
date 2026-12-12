use otherwise_net::filters::Filters;
use std::{
    io::{self, Write},
    time::Instant,
};
fn pause() {
    io::stdout().flush().unwrap();
    io::stdin().read_line(&mut String::new()).unwrap();
}
fn main() {
    println!("baseline");
    pause();
    let start = Instant::now();
    let filters = Filters::load(std::path::Path::new("filters-local")).unwrap();
    println!("loaded_ms={}", start.elapsed().as_millis());
    pause();
    std::hint::black_box(filters);
}
