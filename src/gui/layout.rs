//! Platform-neutral placement of widgets, in logical pixels.

use std::rc::Rc;

use super::{Kind, WidgetState};

const MARGIN: i32 = 12;
const GAP: i32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Frame {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

type Placements = Vec<(Rc<WidgetState>, Frame)>;

/// Frames of every visible control for a content area of `width`.
pub(crate) fn arrange(widgets: &[Rc<WidgetState>], width: i32) -> Placements {
    let mut out = Vec::new();
    stack(
        widgets,
        MARGIN,
        MARGIN,
        (width - 2 * MARGIN).max(0),
        &mut out,
    );
    out
}

/// Places widgets one below the other and returns the height used.
fn stack(widgets: &[Rc<WidgetState>], x: i32, y: i32, width: i32, out: &mut Placements) -> i32 {
    let mut used = 0;
    for widget in widgets {
        let top = if used == 0 { 0 } else { used + GAP };
        let height = place(widget, x, y + top, width, out);
        if height > 0 {
            used = top + height;
        }
    }
    used
}

fn place(widget: &Rc<WidgetState>, x: i32, y: i32, width: i32, out: &mut Placements) -> i32 {
    let height = match widget.kind {
        Kind::Column => {
            let children = widget.children.borrow().clone();
            return stack(&children, x, y, width, out);
        }
        Kind::Row => {
            let children = widget.children.borrow().clone();
            let count = children.len() as i32;
            if count == 0 {
                return 0;
            }
            // Children share the width equally.
            let each = ((width - GAP * (count - 1)) / count).max(0);
            let mut tallest = 0;
            for (index, child) in children.iter().enumerate() {
                let left = x + index as i32 * (each + GAP);
                tallest = tallest.max(place(child, left, y, each, out));
            }
            return tallest;
        }
        Kind::Label | Kind::CheckBox => 20,
        Kind::TextInput => 26,
        Kind::Button => 32,
    };
    let frame = Frame {
        x,
        y,
        width,
        height,
    };
    out.push((widget.clone(), frame));
    height
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(widgets: &[Rc<WidgetState>]) -> Vec<(i32, i32, i32, i32)> {
        arrange(widgets, 224)
            .iter()
            .map(|(_, f)| (f.x, f.y, f.width, f.height))
            .collect()
    }

    #[test]
    fn rows_share_width_and_columns_stack() {
        let row = WidgetState::new(Kind::Row, "");
        let column = WidgetState::new(Kind::Column, "");
        column.children.borrow_mut().extend([
            WidgetState::new(Kind::Label, ""),
            WidgetState::new(Kind::Label, ""),
        ]);
        row.children
            .borrow_mut()
            .extend([WidgetState::new(Kind::Button, ""), column]);
        let below = WidgetState::new(Kind::TextInput, "");

        assert_eq!(
            frames(&[row, below]),
            [
                (12, 12, 96, 32),
                (116, 12, 96, 20),
                (116, 40, 96, 20),
                (12, 68, 200, 26),
            ]
        );
    }

    #[test]
    fn empty_containers_take_no_space() {
        let widgets = [
            WidgetState::new(Kind::Row, ""),
            WidgetState::new(Kind::Column, ""),
            WidgetState::new(Kind::Label, ""),
        ];
        assert_eq!(frames(&widgets), [(12, 12, 200, 20)]);
    }
}
