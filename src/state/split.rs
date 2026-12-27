//! How the canvas is split between the graph and the detail panel: the panel's
//! width, whether it is collapsed, and a drag on its edge. It lasts for the
//! session, like the theme, and both frontends map their keys and mouse onto
//! it: `<` moves the edge left (a wider panel), `>` moves it right (a narrower
//! one, then hidden), as a drag would.

use ratatui::layout::Rect;

/// The panel's width before anyone resizes it, as a share of the canvas: the
/// panel is what you read, the graph beside it keeps the selection in view.
const DEFAULT_SHARE: f32 = 0.7;

/// The most columns the panel takes before anyone resizes it. Its rows are a
/// call and a time, or wrapped prose, and past this they only spread out,
/// while the graph on a wide terminal goes without the room.
const DEFAULT_MAX_COLS: u16 = 100;

/// The widths `<` and `>` step through. Past the narrowest, `>` hides it.
const STOPS: [f32; 7] = [0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];

/// The narrowest panel worth drawing, and the least the graph keeps.
const MIN_PANEL_COLS: u16 = 24;
const MIN_GRAPH_COLS: u16 = 12;

/// The split, and where it was last drawn.
#[derive(Debug, Default, Clone)]
pub struct Split {
    /// The share `<`, `>` or a drag set; `None` until then.
    share: Option<f32>,
    /// The panel is hidden while an agent stays selected.
    pub collapsed: bool,
    /// A press on the panel's edge is being dragged.
    dragging: bool,
    /// The share when the drag began: a drag that hides the panel leaves it
    /// here, so the panel comes back as wide as it was, not at the sliver the
    /// edge last passed.
    drag_start: Option<f32>,
    /// The canvas the split was last drawn in.
    canvas: Rect,
    /// The panel's area at the last draw, where its edge can be grabbed.
    panel: Option<Rect>,
}

impl Split {
    /// The panel's width in a canvas `width` columns wide, or `None` while it
    /// is collapsed.
    pub fn panel_cols(&self, width: u16) -> Option<u16> {
        if self.collapsed {
            return None;
        }
        let share = self.share.unwrap_or(DEFAULT_SHARE);
        let mut cols = (width as f32 * share).round() as u16;
        if self.share.is_none() {
            cols = cols.min(DEFAULT_MAX_COLS);
        }
        // A canvas too narrow to keep both minimums gets the share as it is.
        if width >= MIN_PANEL_COLS + MIN_GRAPH_COLS {
            cols = cols.clamp(MIN_PANEL_COLS, width - MIN_GRAPH_COLS);
        }
        Some(cols.min(width))
    }

    /// Split `canvas` into the graph's area and the panel's, remembering both
    /// for the keys and the mouse.
    pub fn layout(&mut self, canvas: Rect) -> (Rect, Option<Rect>) {
        self.canvas = canvas;
        self.panel = self.panel_cols(canvas.width).map(|cols| Rect {
            x: canvas.right() - cols,
            width: cols,
            ..canvas
        });
        let graph = Rect {
            width: canvas.width - self.panel.map_or(0, |p| p.width),
            ..canvas
        };
        (graph, self.panel)
    }

    /// Forget where the panel was drawn: nothing is selected this frame.
    pub fn clear_area(&mut self) {
        self.panel = None;
    }

    /// The share to step from: what was set, else what the default draws.
    fn share_now(&self) -> f32 {
        if let Some(share) = self.share {
            return share;
        }
        match self.panel_cols(self.canvas.width) {
            Some(cols) if self.canvas.width > 0 => cols as f32 / self.canvas.width as f32,
            _ => DEFAULT_SHARE,
        }
    }

    /// `<`: move the edge left. A hidden panel comes back at the width it had.
    pub fn widen(&mut self) {
        if std::mem::take(&mut self.collapsed) {
            return;
        }
        let now = self.share_now();
        if let Some(&next) = STOPS.iter().find(|&&s| s > now + 0.01) {
            self.share = Some(next);
        }
    }

    /// `>`: move the edge right, and past the narrowest width hide the panel.
    pub fn narrow(&mut self) {
        if self.collapsed {
            return;
        }
        let now = self.share_now();
        match STOPS.iter().rev().find(|&&s| s < now - 0.01) {
            Some(&next) => self.share = Some(next),
            None => self.collapsed = true,
        }
    }

    /// A left press at a cell: grabs the edge when it lands on the panel's
    /// border, or the column just left of it. Returns whether it did.
    pub fn press(&mut self, col: u16, row: u16) -> bool {
        let Some(p) = self.panel else {
            return false;
        };
        let on_edge = (col == p.x || col + 1 == p.x) && row >= p.y && row < p.bottom();
        self.dragging = on_edge;
        self.drag_start = self.share;
        on_edge
    }

    /// A drag to `col`: the edge follows it, and dragged most of the way to
    /// the right the panel hides (dragging back brings it out again). Returns
    /// whether a drag of the edge is under way.
    pub fn drag(&mut self, col: u16) -> bool {
        if !self.dragging || self.canvas.width == 0 {
            return false;
        }
        let cols = self.canvas.right().saturating_sub(col);
        self.collapsed = cols < MIN_PANEL_COLS / 2;
        self.share = if self.collapsed {
            self.drag_start
        } else {
            Some((cols as f32 / self.canvas.width as f32).clamp(0.0, 1.0))
        };
        true
    }

    /// The button came up. Returns whether it ended a drag of the edge.
    pub fn release(&mut self) -> bool {
        std::mem::take(&mut self.dragging)
    }

    /// The selection was cleared: the next one opens the panel again.
    pub fn deselected(&mut self) {
        self.collapsed = false;
        self.dragging = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas(width: u16) -> Rect {
        Rect::new(0, 0, width, 40)
    }

    #[test]
    fn the_default_is_most_of_the_canvas_up_to_the_cap() {
        let split = Split::default();
        assert_eq!(split.panel_cols(100), Some(70));
        assert_eq!(split.panel_cols(250), Some(DEFAULT_MAX_COLS), "not 175");
    }

    #[test]
    fn angle_brackets_move_the_edge_and_past_the_narrowest_it_hides() {
        let mut split = Split::default();
        split.layout(canvas(100));
        split.widen(); // 70% → 80%
        assert_eq!(split.panel_cols(100), Some(80));
        split.widen(); // already widest
        assert_eq!(split.panel_cols(100), Some(80));
        for _ in 0..6 {
            split.narrow();
        }
        assert_eq!(split.panel_cols(100), Some(24), "20% clamps to the minimum");
        split.narrow();
        assert!(split.collapsed);
        assert_eq!(split.layout(canvas(100)), (canvas(100), None));
        split.narrow(); // stays hidden
        split.widen();
        assert_eq!(split.panel_cols(100), Some(24), "comes back as it was");
    }

    #[test]
    fn stepping_from_the_capped_default_starts_where_it_is_drawn() {
        let mut split = Split::default();
        split.layout(canvas(250));
        let drawn = split.panel_cols(250).unwrap() as f32 / 250.0;
        split.narrow();
        let next = split.panel_cols(250).unwrap() as f32 / 250.0;
        assert!(next < drawn, "{next} < {drawn}");
    }

    #[test]
    fn the_edge_drags_and_dragging_it_away_hides_the_panel() {
        let mut split = Split::default();
        let (graph, panel) = split.layout(canvas(100));
        let edge = panel.unwrap().x;
        assert_eq!(graph.width + panel.unwrap().width, 100);
        assert!(
            !split.press(edge - 5, 3),
            "a press on the graph is not the edge"
        );
        assert!(!split.drag(50));
        assert!(split.press(edge, 3));
        assert!(split.drag(40));
        assert_eq!(split.panel_cols(100), Some(60));
        assert!(split.drag(95));
        assert!(split.collapsed);
        assert!(split.drag(40), "the drag goes on while it is hidden");
        assert!(!split.collapsed);
        assert!(split.release());
        assert!(!split.release());
        assert!(!split.drag(10));
    }

    #[test]
    fn a_drag_that_hides_the_panel_keeps_the_width_it_began_with() {
        let mut split = Split::default();
        let (_, panel) = split.layout(canvas(100));
        let edge = panel.unwrap().x;
        assert!(split.press(edge, 3));
        // The edge sweeps right through every column on its way to hiding.
        for col in edge..100 {
            split.drag(col);
        }
        split.release();
        assert!(split.collapsed);
        split.widen();
        assert_eq!(split.panel_cols(100), Some(70), "back as it was");
    }

    #[test]
    fn clearing_the_selection_opens_the_panel_again() {
        let mut split = Split::default();
        split.layout(canvas(100));
        for _ in 0..7 {
            split.narrow();
        }
        assert!(split.collapsed);
        split.deselected();
        assert!(!split.collapsed);
    }

    #[test]
    fn the_graph_keeps_its_minimum() {
        let mut split = Split::default();
        split.layout(canvas(60));
        split.widen();
        assert_eq!(split.panel_cols(60), Some(60 - MIN_GRAPH_COLS));
    }
}
