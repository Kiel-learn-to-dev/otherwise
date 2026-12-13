#![forbid(unsafe_code)]
//! Bounded HTML projection for the renderer and bundled fixture. No script or resource loader.
pub mod dom;
mod tree;
use html5ever::{parse_document, tendril::TendrilSink};

#[derive(Default, Debug, PartialEq)]
pub struct Article {
    pub heading: String,
    pub paragraphs: Vec<String>,
    pub links: Vec<String>,
}

/// Largest document the engine parses. Matches the host's download cap.
pub const MAX_SOURCE: usize = 1 << 20;

pub fn parse(source: &str) -> Option<dom::Document> {
    if source.len() > MAX_SOURCE {
        return None;
    }
    Some(parse_document(tree::Sink::default(), Default::default()).one(source))
}
pub fn read_fixture(source: &str) -> Option<Article> {
    if source.len() > 64 * 1024 {
        return None;
    }
    let article = parse(source)?.article();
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

#[test]
fn links_follow_document_order() {
    let article=read_fixture("<h1>Bài</h1><p>Mở <a href='/b'>tin</a><template><a href='/no'>ẩn</a></template><a href='c'>thêm</a>").unwrap();
    assert_eq!(article.links, ["/b", "c"]);
}

#[test]
fn retains_structure_and_inert_template() {
    use dom::Kind;
    let d=parse("<!doctype html><html lang=vi><html lang=fr dir=ltr><body><p>Hà<!--ẩn--> Nội</p><template><p>khác</p></template><svg><circle/></svg>").unwrap();
    let html = d.find("html").unwrap();
    assert_eq!(d.attr(html, "lang"), Some("vi"));
    assert_eq!(d.attr(html, "dir"), Some("ltr"));
    assert_eq!(d.quirks, html5ever::tree_builder::QuirksMode::NoQuirks);
    assert!(matches!(
        d.kind(d.children(d.root()).next().unwrap()),
        Some(Kind::Doctype(..))
    ));
    let fragment = d.template(d.find("template").unwrap()).unwrap();
    assert!(d.children(fragment).next().is_some());
    assert_eq!(
        d.name(d.find("circle").unwrap()).unwrap().ns,
        html5ever::ns!(svg)
    );
    assert_eq!(d.article().paragraphs, ["Hà Nội"]);
}

#[test]
fn table_foster_parenting() {
    let d = parse("<table>trước<tr><td>trong</table>").unwrap();
    let body = d.find("body").unwrap();
    let children = d.children(body).collect::<Vec<_>>();
    assert_eq!(d.text(children[0]), Some("trước"));
    assert_eq!(children[1], d.find("table").unwrap());
}
pub mod layout;
pub mod paint;
pub mod style;
