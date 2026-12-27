//! Render untrusted mail offscreen with Blitz; Rune owns the reading pane and scrolling.

mod selection;
mod semantics;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

use anyrender::ImageRenderer;
use anyrender_vello_cpu::VelloCpuImageRenderer;
use blitz_dom::{BaseDocument, DocumentConfig, Point, UserAgentStylesheet, local_name};
use blitz_html::HtmlDocument;
use blitz_traits::{
    net::DummyNetProvider,
    shell::{ColorScheme, Viewport},
    time::Timestamp,
};
use cursor_icon::CursorIcon;
use hato_domain::MessageDetail;
use rune::{
    Color, Cursor, Drag, El, IntersectionSpec, Key, Pixels, PopupItem, PopupMenu, TextStyle, Tx,
    col, el, memo, text,
};
use selection::SelectionLayer;
use url::Url;

use crate::model::AppState;

const FRAME: &str = "mail-html-frame";
const DOCUMENT: &str = "mail-html-document";
const MAX_HTML_BYTES: usize = 1024 * 1024;
const MAX_RASTER_WIDTH: u32 = 4096;
const MAX_RASTER_HEIGHT: u32 = 32_768;
const MAX_RASTER_PIXELS: u32 = 16 * 1024 * 1024;
const STRIP_HEIGHT: u32 = 1024;
static MAIL_CSS: LazyLock<UserAgentStylesheet> = LazyLock::new(|| {
    UserAgentStylesheet::parse(concat!(
        "body { margin: 0; overflow-wrap: anywhere; font: 14px/1.5 sans-serif; }",
        "img, table { max-width: 100%; } a:any-link { cursor: pointer; }",
        "iframe, frame, object, embed, audio, video, form, input, button, select, textarea ",
        "{ display: none !important; }",
        "* { animation: none !important; transition: none !important; }",
    ))
});
static COLLAPSED_QUOTES: LazyLock<UserAgentStylesheet> =
    LazyLock::new(|| UserAgentStylesheet::parse("blockquote { display: none !important; }"));

pub(super) fn body(
    detail: &MessageDetail,
    show_quotes: bool,
    style: TextStyle,
    color: Color,
    gap: f32,
    scale: f32,
) -> El {
    let plain = |value: &str| plain_body(value, style, color, gap);
    let fallback = || {
        let value = detail.reader_text();
        if show_quotes {
            plain(value)
        } else if value.lines().any(is_quoted_line) {
            plain(&without_quoted_lines(value))
        } else if detail
            .body_html
            .as_deref()
            .is_some_and(|html| !html.trim().is_empty())
        {
            // MIME may have flattened HTML quotes into unmarked text. If the HTML
            // couldn't be inspected, don't expose an ambiguous alternative while collapsed.
            col()
        } else {
            plain(value)
        }
    };
    let Some(html) = detail
        .body_html
        .as_deref()
        .filter(|html| !html.trim().is_empty() && html.len() <= MAX_HTML_BYTES)
    else {
        return fallback();
    };

    let width =
        memo::layout_with(FRAME, move |rect| (rect[2] * scale).floor() as u32).unwrap_or_default();
    let viewport_height = (memo::window_height().unwrap_or(800.0) * scale).ceil() as u32;
    let frame = col().key(FRAME).w_full().min_w(0.0);
    if width == 0 {
        // The pane width isn't known on the first layout pass.
        return frame;
    }
    let version = (
        detail.summary.id.as_str(),
        html,
        width,
        viewport_height,
        scale.to_bits(),
        show_quotes,
        style,
        color,
        gap.to_bits(),
        detail.reader_text(),
    );
    frame.child(memo(DOCUMENT, version, || {
        paint_html(
            html,
            Viewport::new(width, viewport_height.max(1), scale, ColorScheme::Light),
            show_quotes,
            |doc| {
                if !show_quotes
                    && let Some(body) = doc
                        .query_selector("body")
                        .ok()
                        .flatten()
                        .and_then(|id| doc.get_node(id))
                {
                    let value = semantics::text(doc, body);
                    if !value.is_empty()
                        || doc.query_selector("blockquote").ok().flatten().is_some()
                    {
                        return plain(&without_quoted_lines(&value));
                    }
                }
                fallback()
            },
        )
        .unwrap_or_else(fallback)
    }))
}

fn is_quoted_line(line: &str) -> bool {
    line.trim_start().starts_with('>')
}

fn without_quoted_lines(value: &str) -> String {
    let mut out = String::new();
    for line in value
        .split_inclusive('\n')
        .filter(|line| !is_quoted_line(line))
    {
        out.push_str(line);
    }
    out
}

fn plain_body(value: &str, style: TextStyle, color: Color, gap: f32) -> El {
    value
        .split("\n\n")
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .fold(col().w_full().min_w(0.0).gap(gap), |body, part| {
            body.child(
                text(part.to_owned())
                    .font(style)
                    .color(color)
                    .wrap()
                    .selectable(true),
            )
        })
}

fn document(html: &str, viewport: Viewport, show_quotes: bool) -> BaseDocument {
    let mut config = DocumentConfig {
        viewport: Some(viewport),
        // Covers every resource path through Blitz: images, stylesheets, fonts and frames.
        // No script runtime, navigation provider, local file loader or network client is installed.
        net_provider: Some(Arc::new(DummyNetProvider)),
        ..Default::default()
    };
    config.ua_stylesheets.push(MAIL_CSS.clone());
    if !show_quotes {
        config.ua_stylesheets.push(COLLAPSED_QUOTES.clone());
    }
    let mut doc = HtmlDocument::from_html(html, config).into_inner();
    doc.resolve_frame(Timestamp::ZERO);
    doc
}

fn paint_html(
    html: &str,
    viewport: Viewport,
    show_quotes: bool,
    fallback: impl Fn(&BaseDocument) -> El,
) -> Option<El> {
    let scale = viewport.scale();
    let (width, _) = viewport.window_size;
    let mut doc = document(html, viewport, show_quotes);
    if width > MAX_RASTER_WIDTH {
        return Some(fallback(&doc));
    }
    let root = doc.try_root_element()?;
    let content_width = root.scroll_width().ceil().max(width as f32 / scale);
    let css_to_px = width as f32 / content_width;
    let height = (root.scroll_height() * css_to_px).ceil() as u32;
    if height == 0 || height > MAX_RASTER_HEIGHT || width * height > MAX_RASTER_PIXELS {
        return Some(fallback(&doc));
    }

    let mut renderer = VelloCpuImageRenderer::new(width, height.min(STRIP_HEIGHT));
    let mut strips = Vec::new();
    let mut any_ink = false;
    for top in (0..height).step_by(STRIP_HEIGHT as usize) {
        let rows = (height - top).min(STRIP_HEIGHT);
        let (rgba, ink) = paint_strip(&mut renderer, &mut doc, width, top, rows, css_to_px);
        any_ink |= ink;
        strips.push(Strip {
            pixels: Pixels::from_rgba(width, rows, rgba),
            visible: false,
            stale: false,
        });
    }
    if !any_ink {
        return Some(fallback(&doc));
    }

    let hover_styles = doc.stylesheet_owner_nodes().any(|sheet| {
        (0..doc.stylesheet_rule_count(sheet, &[]).unwrap_or_default()).any(|index| {
            doc.stylesheet_rule_info(sheet, &[index])
                .is_some_and(|rule| rule.css_text.contains(":hover"))
        })
    });
    let selection = SelectionLayer::default();
    let zoom = css_to_px / scale;
    let overlay = selection.overlay();
    let page = Rc::new(RefCell::new(Page {
        doc,
        renderer,
        strips,
        width,
        css_to_px,
        zoom,
        selection,
        hover_styles,
    }));
    let mut surface = semantics::decorate(
        col().w_full().min_w(0.0),
        &page,
        width as f32 / scale,
        height as f32 / scale,
    );
    for (index, strip) in page.borrow().strips.iter().enumerate() {
        let mut image = el()
            .key(format!("mail-html-paint-{index}"))
            .w_full()
            .h(strip.pixels.size().1 as f32 / scale)
            .pixels(&strip.pixels)
            .a11y_hidden();
        if hover_styles {
            let page = Rc::clone(&page);
            image = image.on_intersection_any(IntersectionSpec::new(), move |entry, tx| {
                page.borrow_mut()
                    .set_strip_visible(index, entry.is_intersecting);
                tx.live_only();
            });
        }
        surface = surface.child(image);
    }
    surface = surface.child(overlay);
    let link_page = Rc::clone(&page);
    let drag_page = Rc::clone(&page);
    let menu_page = Rc::clone(&page);
    let pointer_page = Rc::clone(&page);
    let leave_page = Rc::clone(&page);
    Some(
        surface
            .on_background_press(move |_: &mut AppState, tx: &mut Tx| {
                if let Some(point) = tx.press_point() {
                    link_page.borrow().press_link(point.x, point.y, tx);
                }
            })
            .focusable(true)
            .on_pointer_move_any(move |pointer, tx| {
                if !pointer.touch() && !pointer.pressing {
                    let cursor = pointer_page.borrow_mut().hover(pointer.x, pointer.y);
                    tx.set_cursor(Some(cursor));
                    tx.live_only();
                }
            })
            .on_hover_change_any(move |inside, tx| {
                if !inside {
                    leave_page.borrow_mut().leave();
                    tx.set_cursor(None);
                    tx.live_only();
                }
            })
            .touch_drag_axis(true)
            .on_drag_any(move |drag, tx| drag_page.borrow_mut().drag(drag, tx))
            .on_key_any(move |key, tx| {
                let selection = page.borrow();
                if matches!(key.key, Key::Command('c' | 'C'))
                    && let Some(text) = selection.doc.get_selected_text()
                {
                    tx.copy(text);
                    return true;
                }
                false
            })
            .on_secondary_press_local(move |_: &mut AppState, point, tx| {
                if let Some(text) = menu_page.borrow().doc.get_selected_text() {
                    let menu = PopupMenu::new().item(PopupItem::new("copy", "复制"));
                    tx.popup_menu(menu, point.window(), move |_: &mut AppState, picked, tx| {
                        if picked == Some("copy") {
                            tx.copy(text);
                        }
                    });
                }
            }),
    )
}

fn paint_strip(
    renderer: &mut VelloCpuImageRenderer,
    doc: &mut BaseDocument,
    width: u32,
    top: u32,
    rows: u32,
    css_to_px: f32,
) -> (Vec<u8>, bool) {
    renderer.resize(width, rows);
    let zoom = css_to_px / doc.viewport().scale();
    doc.set_viewport_scroll(Point {
        x: 0.0,
        y: f64::from(top) / f64::from(css_to_px),
    });
    let mut rgba = Vec::new();
    renderer.render_to_vec(
        |scene| blitz_paint::paint_scene(scene, doc, f64::from(zoom), width, rows, 0, 0),
        &mut rgba,
    );
    doc.set_viewport_scroll(Point { x: 0.0, y: 0.0 });

    // Composite Vello's premultiplied pixels on white, the HTML canvas default.
    let mut ink = false;
    for pixel in rgba.chunks_exact_mut(4) {
        ink |= pixel[3] != 0;
        let paper = 255 - pixel[3];
        for channel in &mut pixel[..3] {
            *channel = channel.saturating_add(paper);
        }
        pixel[3] = 255;
    }
    (rgba, ink)
}

struct Strip {
    pixels: Pixels,
    visible: bool,
    stale: bool,
}

struct Page {
    doc: BaseDocument,
    renderer: VelloCpuImageRenderer,
    strips: Vec<Strip>,
    width: u32,
    css_to_px: f32,
    zoom: f32,
    selection: SelectionLayer,
    hover_styles: bool,
}

impl Page {
    fn drag(&mut self, drag: &Drag, tx: &mut Tx) {
        self.selection.drag(&mut self.doc, self.zoom, drag, tx);
    }

    fn press_link(&self, x: f32, y: f32, tx: &mut Tx) {
        if !self.doc.has_text_selection()
            && let Some(url) = link_at(&self.doc, x / self.zoom, y / self.zoom)
        {
            let _ = tx.open_url_redacted(url.as_str());
        }
    }

    fn hover(&mut self, x: f32, y: f32) -> Cursor {
        if self.doc.set_hover_to(x / self.zoom, y / self.zoom) && self.hover_styles {
            self.restyle_hover();
        }
        match self.doc.get_cursor() {
            Some(CursorIcon::Pointer) => Cursor::Pointer,
            Some(CursorIcon::Text | CursorIcon::VerticalText) => Cursor::Text,
            Some(CursorIcon::NotAllowed | CursorIcon::NoDrop) => Cursor::NotAllowed,
            _ => Cursor::Default,
        }
    }

    fn leave(&mut self) {
        if self.doc.clear_hover() && self.hover_styles {
            self.restyle_hover();
        }
    }

    fn restyle_hover(&mut self) {
        self.doc.resolve_at_frame_time();

        // An ancestor/sibling selector can restyle any strip. Defer offscreen work
        // until the scroll pane actually draws that strip.
        for strip in &mut self.strips {
            strip.stale = true;
        }
        self.repaint_visible();
        self.selection.update(&self.doc, self.zoom);
    }

    fn set_strip_visible(&mut self, index: usize, visible: bool) {
        let strip = &mut self.strips[index];
        strip.visible = visible;
        if visible && strip.stale {
            self.repaint_visible();
        }
    }

    fn repaint_visible(&mut self) {
        if !self.strips.iter().any(|strip| strip.visible && strip.stale) {
            return;
        }
        // The separately drawn selection must not become baked into a refreshed strip.
        let ranges = self.doc.get_text_selection_ranges();
        let endpoints = ranges.first().zip(ranges.last());
        if endpoints.is_some() {
            self.doc.clear_text_selection();
        }
        for (index, strip) in self.strips.iter_mut().enumerate() {
            if strip.visible && strip.stale {
                let top = index as u32 * STRIP_HEIGHT;
                let rows = strip.pixels.size().1;
                let (rgba, _) = paint_strip(
                    &mut self.renderer,
                    &mut self.doc,
                    self.width,
                    top,
                    rows,
                    self.css_to_px,
                );
                strip.pixels.set(self.width, rows, rgba);
                strip.stale = false;
            }
        }
        if let Some((&(start_node, start, _), &(end_node, _, end))) = endpoints {
            self.doc
                .set_text_selection(start_node, start, end_node, end);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hovering_does_not_repaint_an_offscreen_strip() {
        let width = 80;
        let html = concat!(
            "<style>body { background: red } body:hover { background: blue }</style>",
            "<div style='height:1500px'>Hover here</div>",
        );
        let mut doc = document(
            html,
            Viewport::new(width, 200, 1.0, ColorScheme::Light),
            true,
        );
        let mut renderer = VelloCpuImageRenderer::new(width, STRIP_HEIGHT);
        let strips = [0, STRIP_HEIGHT]
            .into_iter()
            .map(|top| {
                let (rgba, _) = paint_strip(&mut renderer, &mut doc, width, top, STRIP_HEIGHT, 1.0);
                Strip {
                    pixels: Pixels::from_rgba(width, STRIP_HEIGHT, rgba),
                    visible: top == 0,
                    stale: false,
                }
            })
            .collect();
        let mut page = Page {
            doc,
            renderer,
            strips,
            width,
            css_to_px: 1.0,
            zoom: 1.0,
            selection: SelectionLayer::default(),
            hover_styles: true,
        };
        let original_first = page.strips[0].pixels.rgba();
        let original_second = page.strips[1].pixels.rgba();
        page.hover(4.0, 8.0);
        assert_ne!(page.strips[0].pixels.rgba(), original_first);
        assert_eq!(page.strips[1].pixels.rgba(), original_second);
        page.set_strip_visible(1, true);
        assert_ne!(page.strips[1].pixels.rgba(), original_second);
        page.leave();
        assert_eq!(page.strips[1].pixels.rgba(), original_second);
    }
}

fn allowed_url(href: Option<&str>) -> Option<Url> {
    let url = Url::parse(href?).ok()?;
    matches!(url.scheme(), "https" | "http" | "mailto").then_some(url)
}

fn link_at(doc: &BaseDocument, x: f32, y: f32) -> Option<Url> {
    let mut node = doc.get_node(doc.hit(x, y)?.node_id)?;
    loop {
        if node.data.is_element_with_tag_name(&local_name!("a")) {
            return allowed_url(node.attr(local_name!("href")));
        }
        node = doc.get_node(node.parent?)?;
    }
}
