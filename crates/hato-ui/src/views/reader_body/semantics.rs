use std::{cell::RefCell, rc::Rc};

use blitz_dom::{BaseDocument, Node, NodeData, local_name};
use rune::{Color, El, Key, Tx, el};

use crate::model::AppState;

use super::Page;

const LINK: &str = "mail-html-link-";

pub(super) fn text(doc: &BaseDocument, root: &Node) -> String {
    let mut value = String::new();
    walk(doc, root, |node, _| {
        if let NodeData::Text(data) = &node.data {
            value.push_str(&data.content);
        } else if (node.is_or_contains_block()
            || node.data.is_element_with_tag_name(&local_name!("br")))
            && !value.is_empty()
            && !value.ends_with('\n')
        {
            value.push('\n');
        }
    });
    value.trim().to_owned()
}

pub(super) fn decorate(
    mut surface: El,
    page: &Rc<RefCell<Page>>,
    surface_width: f32,
    surface_height: f32,
) -> El {
    let model = page.borrow();
    let doc = &model.doc;
    let zoom = model.zoom;
    let Some(root) = doc
        .query_selector("body")
        .ok()
        .flatten()
        .and_then(|id| doc.get_node(id))
    else {
        return surface;
    };
    surface = surface.role("document").label(text(doc, root));
    let mut links = Vec::new();
    walk(doc, root, |node, leaving| {
        if leaving || !node.data.is_element_with_tag_name(&local_name!("a")) {
            return;
        }
        let Some(url) = super::allowed_url(node.attr(local_name!("href"))) else {
            return;
        };
        let Some(rect) = doc.get_client_bounding_rect(node.id) else {
            return;
        };
        let x = (rect.x as f32 * zoom).max(0.0);
        let y = (rect.y as f32 * zoom).max(0.0);
        let w = ((rect.x + rect.width) as f32 * zoom).min(surface_width) - x;
        let h = ((rect.y + rect.height) as f32 * zoom).min(surface_height) - y;
        if !(w > 0.0 && h > 0.0) {
            return;
        }
        let label = node
            .attr(local_name!("aria-label"))
            .filter(|label| !label.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| text(doc, node));
        let label = if label.is_empty() {
            url.as_str().to_owned()
        } else {
            label
        };
        let key = format!("{LINK}{}", links.len());
        let focus_key = key.clone();
        let drag_page = Rc::clone(page);
        let page = Rc::clone(page);
        let url = Rc::new(url);
        let key_url = Rc::clone(&url);
        links.push(
            el().key(key)
                .role("link")
                .label(label)
                .pin(Some(x), Some(y), None, None)
                .size(w, h)
                .focusable(true)
                .focus_ring(2.0, 1.0, Color::srgb(0x2476DB))
                .touch_drag_axis(true)
                .on_drag_any(move |drag, tx| {
                    let local = rune::Drag {
                        x: x + drag.x,
                        y: y + drag.y,
                        ..*drag
                    };
                    drag_page.borrow_mut().drag(&local, tx);
                })
                .on_focus_change_any(move |focused, tx| {
                    if focused && tx.focus_visible() {
                        tx.scroll_into_view(&focus_key);
                    }
                })
                .on_key_any(move |key, tx| {
                    if key.key != Key::Enter {
                        return false;
                    }
                    let _ = tx.open_url_redacted(key_url.as_str());
                    true
                })
                .on_press(move |_: &mut AppState, tx: &mut Tx| {
                    if let Some(point) = tx.press_point() {
                        // Resolve pointer hits against the live DOM, not the original link box.
                        page.borrow().press_link(x + point.x, y + point.y, tx);
                    } else {
                        let _ = tx.open_url_redacted(url.as_str());
                    }
                }),
        );
    });
    surface.children(links)
}

fn walk(doc: &BaseDocument, root: &Node, mut visit: impl FnMut(&Node, bool)) {
    let mut pending = vec![(root.id, false)];
    while let Some((id, leaving)) = pending.pop() {
        let Some(node) = doc.get_node(id) else {
            continue;
        };
        if leaving {
            visit(node, true);
            continue;
        }
        match &node.data {
            NodeData::Text(_) => visit(node, false),
            NodeData::Element(_)
                if !node.display_style().is_some_and(|d| d.is_none())
                    && node.attr(local_name!("aria-hidden")) != Some("true")
                    && doc.resolved_style_value(id, "visibility") == "visible" =>
            {
                visit(node, false);
                pending.push((id, true));
                pending.extend(node.children.iter().rev().map(|&child| (child, false)));
            }
            _ => {}
        }
    }
}
