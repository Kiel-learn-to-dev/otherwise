use adblock::{Engine, request::Request};

pub struct Filters(Engine);
impl Filters {
    pub fn parse(text: &str) -> Self {
        Self(Engine::new_with_list_text(text))
    }
    pub fn blocks(&self, url: &str, source: &str, kind: &str) -> bool {
        Request::new(url, source, kind, "GET")
            .map_or(true, |r| self.0.check_network_request(&r).should_block())
    }
}

use sha2::{Digest, Sha256};
use std::{
    io::{self, Read},
    path::Path,
};

const PINNED: [(&str, &str); 2] = [
    (
        "easylist.txt",
        "0EA707CCBD1727E08F7004C4BE9A2F4D743ADE5BBB2BFEA717B01BBE2B5181C7",
    ),
    (
        "abpvn.txt",
        "40C9E6AB9FA067E9A873D9D8DC2A0AE92B87D0A0DC6C8656CE6120B4B4B01EC7",
    ),
];
impl Filters {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let mut text = String::new();
        for (name, hash) in PINNED {
            let start = text.len();
            std::fs::File::open(dir.join(name))?
                .take(4 * 1024 * 1024 + 1)
                .read_to_string(&mut text)?;
            let list = &text.as_bytes()[start..];
            if list.len() > 4 * 1024 * 1024 || format!("{:X}", Sha256::digest(list)) != hash {
                return Err(io::ErrorKind::InvalidData.into());
            }
            text.push('\n');
        }
        Ok(Self::parse(&text))
    }
}
