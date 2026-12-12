#![forbid(unsafe_code)]
//! Text projection for trusted, bundled HTML only. No script or resource loader.
mod tree;
use html5ever::{parse_document, tendril::TendrilSink};

#[derive(Default, Debug, PartialEq)]
pub struct Article {
    pub heading: String,
    pub paragraphs: Vec<String>,
}

pub fn read_fixture(source: &str) -> Option<Article> {
    if source.len() > 64 * 1024 {
        return None;
    }
    let article = parse_document(tree::Sink::default(), Default::default()).one(source);
    (!article.heading.is_empty() && !article.paragraphs.is_empty()).then_some(article)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projects_visible_blocks_in_order() {
        let html = "<title>Title</title><h1>Gió &amp; mây</h1><p> Mùa <b>thu</b>  Hà Nội<p>Hai<br>ngày<script>secret()</script><template><p>hidden</p></template>";
        let a = read_fixture(html).unwrap();
        assert_eq!(a.heading, "Gió & mây");
        assert_eq!(a.paragraphs, ["Mùa thu Hà Nội", "Hai ngày"]);
    }
    #[test]
    fn rejects_incomplete_or_large_documents() {
        assert!(read_fixture("<h1>A</h1>").is_none());
        let s = "<h1>A</h1><p>B";
        let at_limit = s.to_owned() + &" ".repeat(65536 - s.len());
        assert!(read_fixture(&at_limit).is_some());
        assert!(read_fixture(&(at_limit + "x")).is_none());
    }
    #[test]
    fn reparsing_does_not_share_documents() {
        for i in 0..100 {
            assert_eq!(
                read_fixture(&format!("<h1>{i}</h1><p>ok")).unwrap().heading,
                i.to_string()
            );
        }
    }
}
