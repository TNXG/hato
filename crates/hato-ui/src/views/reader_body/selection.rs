use blitz_dom::{BaseDocument, Node, NodeId};
use kurbo::{Affine, Point, Rect};
use parley::{
    Affinity,
    editing::{Cursor, Selection},
};
use rune::{Color, Drag, El, LiveShape, Phase, Shape, Tx, el};

#[derive(Default)]
pub(super) struct SelectionLayer {
    shape: LiveShape,
    focus: Option<(NodeId, usize)>,
}

impl SelectionLayer {
    pub(super) fn overlay(&self) -> El {
        el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .a11y_hidden()
            .clip_rounded(0.0)
            .live_shape(&self.shape)
    }

    pub(super) fn drag(&mut self, doc: &mut BaseDocument, zoom: f32, drag: &Drag, tx: &mut Tx) {
        let point = (drag.x / zoom, drag.y / zoom);
        match drag.phase {
            Phase::Down => {
                doc.clear_text_selection();
                self.focus = doc.find_text_position(point.0, point.1);
                if let Some((node, offset)) = self.focus {
                    doc.set_text_selection(node, offset, node, offset);
                }
                tx.focus(super::DOCUMENT, false);
            }
            Phase::Move if drag.dx.hypot(drag.dy) > 3.0 => {
                tx.live_only();
                let Some(next) = doc.find_text_position(point.0, point.1) else {
                    return;
                };
                if self.focus.is_none() || self.focus == Some(next) {
                    return;
                }
                self.focus = Some(next);
                doc.update_selection_focus(next.0, next.1);
            }
            Phase::Up if drag.cancelled() => {
                tx.live_only();
                doc.clear_text_selection();
                self.focus = None;
            }
            _ => return,
        }
        self.update(doc, zoom);
    }

    pub(super) fn update(&self, doc: &BaseDocument, zoom: f32) {
        self.shape.update(|shape| selection_shape(doc, zoom, shape));
    }
}

fn selection_shape(doc: &BaseDocument, zoom: f32, mut shape: Shape) -> Shape {
    let tint = Color::srgb(0x2476DB).alpha(0.30);
    let scale = doc.viewport().scale_f64();
    let to_points = Affine::scale(f64::from(zoom) / scale);
    for (node, start, end) in doc.get_text_selection_ranges() {
        let Some(node) = doc.get_node(node) else {
            continue;
        };
        let Some(text) = node
            .element_data()
            .and_then(|data| data.inline_layout_data.as_deref())
        else {
            continue;
        };
        let layout = node.final_layout();
        let scroll = node.scroll_offset();
        let origin = (
            (f64::from(
                layout.border.left + layout.padding.left + text.content_box_subpixel_offset.x,
            ) - scroll.x)
                * scale,
            (f64::from(
                layout.border.top
                    + layout.padding.top
                    + text.content_box_subpixel_offset.y
                    + text.block_offset,
            ) - scroll.y)
                * scale,
        );
        let geometry = to_points * content_transform(node, scale) * Affine::translate(origin);
        let layout = &text.layout;
        let anchor = Cursor::from_byte_index(layout, start, Affinity::Downstream);
        let focus = Cursor::from_byte_index(layout, end, Affinity::Downstream);
        Selection::new(anchor, focus).geometry_with(layout, |rect, _| {
            let rect = Rect::new(rect.x0, rect.y0, rect.x1, rect.y1);
            shape = highlight_rect(std::mem::take(&mut shape), geometry, rect, tint);
        });
    }
    shape
}

/// Match Blitz's paint-space transform: box location, CSS transform, then the content scroll.
/// Parley returns device-pixel geometry; the overlay converts back to Rune points just once.
fn content_transform(mut node: &Node, scale: f64) -> Affine {
    let mut transform = Affine::IDENTITY;
    loop {
        let location = node.final_layout().location;
        let scroll = node.scroll_offset();
        transform =
            Affine::translate((f64::from(location.x) * scale, f64::from(location.y) * scale))
                * node.transform().as_deref().copied().unwrap_or_default()
                * Affine::translate((-scroll.x * scale, -scroll.y * scale))
                * transform;
        let Some(parent) = node.containing_block() else {
            return transform;
        };
        node = node.with(parent);
    }
}

fn highlight_rect(shape: Shape, transform: Affine, rect: Rect, tint: Color) -> Shape {
    let [_, lean_y, lean_x, ..] = transform.as_coeffs();
    if lean_x == 0.0 && lean_y == 0.0 {
        let rect = transform.transform_rect_bbox(rect);
        return shape.rect(
            [
                rect.x0 as f32,
                rect.y0 as f32,
                rect.width() as f32,
                rect.height() as f32,
            ],
            tint,
        );
    }
    let points = [
        (rect.x0, rect.y0),
        (rect.x1, rect.y0),
        (rect.x1, rect.y1),
        (rect.x0, rect.y0),
        (rect.x1, rect.y1),
        (rect.x0, rect.y1),
    ]
    .map(|(x, y)| {
        let point = transform * Point::new(x, y);
        [point.x as f32, point.y as f32]
    });
    if points.iter().flatten().all(|value| value.is_finite()) {
        shape.triangles(points, [tint])
    } else {
        shape
    }
}
