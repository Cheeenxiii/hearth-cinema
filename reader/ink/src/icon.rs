//! Icons, from their SVG files.

use swash::zeno::{Mask, Transform};

use crate::canvas::{Canvas, Rect, Shade, stamp};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the icon cannot be read: {0}")]
    Read(#[from] roxmltree::Error),
    #[error("the icon is not one shape in a square")]
    Shape,
}

/// One shape, in a square.
#[derive(Debug, Clone)]
pub struct Icon {
    path: String,
    side: f32,
}

impl Icon {
    pub fn read(svg: &str) -> Result<Self, Error> {
        let file = roxmltree::Document::parse(svg)?;
        let view = file.root_element().attribute("viewBox");
        let side = view
            .and_then(|view| view.strip_prefix("0 0 "))
            .and_then(|sides| sides.split_once(' '))
            .filter(|(width, height)| width == height)
            .and_then(|(side, _)| side.parse().ok());
        let mut paths = file.descendants().filter_map(|node| node.attribute("d"));
        match (paths.next(), paths.next(), side) {
            (Some(path), None, Some(side)) if side > 0.0 => Ok(Self {
                path: path.to_owned(),
                side,
            }),
            _ => Err(Error::Shape),
        }
    }

    /// Fills this square with it.
    pub fn draw(&self, canvas: &mut Canvas, (x, y): (i32, i32), side: i32, shade: Shade) {
        let scale = side as f32 / self.side;
        let (cover, placement) = Mask::new(self.path.as_str())
            .transform(Some(Transform::scale(scale, scale)))
            .render();
        canvas.stamp(&stamp(&cover, placement, (x, y)), shade);
    }

    /// The same, in the middle of a rectangle.
    pub fn draw_in(&self, canvas: &mut Canvas, rect: Rect, side: i32, shade: Shade) {
        let at = (
            rect.x + (rect.width - side) / 2,
            rect.y + (rect.height - side) / 2,
        );
        self.draw(canvas, at, side, shade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::{BLACK, WHITE};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const SQUARE: &str = r#"<svg viewBox="0 0 8 8"><path d="M2,2H6V6H2Z"/></svg>"#;

    #[test]
    fn an_icon_is_drawn_to_its_size() -> TestResult {
        let mut canvas = Canvas::new(20, 20);
        Icon::read(SQUARE)?.draw_in(&mut canvas, Rect::new(0, 0, 20, 20), 16, BLACK);
        let expected = |x: i32| if (6..14).contains(&x) { BLACK } else { WHITE };
        let row: Vec<Shade> = (0..20).map(expected).collect();
        assert_eq!(canvas.row(10, 0, 20), row);
        assert_eq!(canvas.row(5, 0, 20), [WHITE; 20]);
        Ok(())
    }

    #[test]
    fn what_is_not_one_shape_is_refused() {
        for svg in [
            r#"<svg viewBox="0 0 8 8"/>"#,
            r#"<svg viewBox="0 0 8 9"><path d="M2,2H6Z"/></svg>"#,
            r#"<svg viewBox="0 0 8 8"><path d="M2,2H6Z"/><path d="M2,2H6Z"/></svg>"#,
        ] {
            assert!(matches!(Icon::read(svg), Err(Error::Shape)), "{svg}");
        }
        assert!(matches!(Icon::read("<svg"), Err(Error::Read(_))));
    }
}
