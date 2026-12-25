#![forbid(unsafe_code)]
use hato_mime::{ReaderBlock, sanitize_html_to_blocks};

#[test]
fn strips_scripts_styles_and_extracts_structured_blocks() {
    let html = concat!(
        "<html><head><style>body{color:red}</style><script>alert('x')</script></head><body>",
        "<h1>Title &amp; More</h1><p>Hello <b>world</b> &lt;3</p><ul><li>One</li><li>Two</li></ul>",
        "<blockquote><p>Original message</p><p>Second line</p></blockquote>",
        "<pre><code>let x = 1;\nlet y = 2;\n</code></pre></body></html>"
    );
    let body = sanitize_html_to_blocks(html);
    assert_eq!(body.blocked_remote_images, 0);
    assert_eq!(body.blocks, vec![
        ReaderBlock::Heading { level: 1, text: "Title & More".into() }, ReaderBlock::Paragraph("Hello world <3".into()),
        ReaderBlock::BulletItem("One".into()), ReaderBlock::BulletItem("Two".into()),
        ReaderBlock::Quote("Original message\nSecond line".into()), ReaderBlock::CodeBlock("let x = 1;\nlet y = 2;".into()),
    ]);
    assert_eq!(body.plain_snippet, "Title & More Hello world <3 One Two Original message Second line let x = 1; let y = 2;");
}

#[test]
fn blocks_remote_images_including_tracking_pixels_but_not_inline_data() {
    let html = concat!(
        "<p>Intro</p>",
        "<img src=\"https://track.example/pixel.gif\" width=\"1\" height=\"1\" alt=\"\">",
        "<img src='http://cdn.example/photo.png' alt='Photo &amp; caption'>",
        "<img src=\"data:image/png;base64,AAAA\" alt=\"inline\"><img src=\"cid:logo@example.com\">",
        "<img src=\"relative/path.png\" alt=\"local\">",
        "<img src=\"  HTTPS://secure.example/a.jpg  \" alt=unquoted>",
        "<IMG SRC=https://upper.example/b.gif ALT=Track>"
    );
    let body = sanitize_html_to_blocks(html);
    assert_eq!(body.blocked_remote_images, 4);
    let placeholders: Vec<_> = body.blocks.iter().filter_map(|b| match b {
        ReaderBlock::RemoteImagePlaceholder { alt, src } => Some((alt.as_str(), src.as_str())),
        _ => None,
    }).collect();
    assert_eq!(placeholders, vec![
        ("", "https://track.example/pixel.gif"), ("Photo & caption", "http://cdn.example/photo.png"),
        ("unquoted", "HTTPS://secure.example/a.jpg"), ("Track", "https://upper.example/b.gif"),
    ]);
    assert!(body.blocks.contains(&ReaderBlock::Paragraph("Intro".into())) && !body.plain_snippet.contains("pixel"));
}

#[test]
fn handles_entities_comments_malformed_markup_and_breaks() {
    let body = sanitize_html_to_blocks(
        "<!-- hidden --><p>A &amp; B &lt; C &#36;5 &#x1F4E8; &nbsp;ok &bogus;</p><p>one<br>two</p><div>unclosed<script>evil()",
    );
    assert_eq!(body.blocks, vec![
        ReaderBlock::Paragraph("A & B < C $5 📨 ok &bogus;".into()),
        ReaderBlock::Paragraph("one\ntwo".into()),
        ReaderBlock::Paragraph("unclosed".into()),
    ]);
    assert!(!body.plain_snippet.contains("hidden") && !body.plain_snippet.contains("evil"));
    let empty = sanitize_html_to_blocks("");
    assert!(empty.blocks.is_empty() && empty.plain_snippet.is_empty());
    assert_eq!(empty.blocked_remote_images, 0);
}

#[test]
fn nested_and_self_closing_markup_is_safe() {
    let body = sanitize_html_to_blocks("<div><p>Alpha</p><p>Beta<br/>Gamma</p><blockquote>Outer<blockquote>Inner</blockquote></blockquote></div>");
    assert_eq!(body.blocks.iter().filter(|b| matches!(b, ReaderBlock::Paragraph(_))).count(), 2);
    assert!(body.blocks.contains(&ReaderBlock::Paragraph("Alpha".into())));
    assert!(body.blocks.contains(&ReaderBlock::Paragraph("Beta\nGamma".into())));
    assert!(body.blocks.contains(&ReaderBlock::Quote("OuterInner".into())));
    let script_self = sanitize_html_to_blocks("<p>ok</p><script src='x.js'/><p>after</p>");
    assert!(script_self.blocks.contains(&ReaderBlock::Paragraph("ok".into())) && script_self.blocks.contains(&ReaderBlock::Paragraph("after".into())));
}
