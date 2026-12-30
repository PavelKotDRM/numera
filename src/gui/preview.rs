//! Native, offline layout of a validated expression. Coordinates are relative
//! to the math axis, so fraction bars and infix operators line up in a row.
use super::*;
use crate::{Expr, Output};

#[derive(Default)]
struct Formula {
    width: f32,
    up: f32,
    down: f32,
    shapes: Vec<Shape>,
}

impl Formula {
    fn height(&self) -> f32 {
        self.up + self.down
    }

    fn overlay(&mut self, child: Self, x: f32, y: f32) {
        self.width = self.width.max(x + child.width);
        self.up = self.up.max(child.up - y);
        self.down = self.down.max(child.down + y);
        for mut shape in child.shapes {
            shape.translate(vec2(x, y));
            self.shapes.push(shape);
        }
    }

    fn then(mut self, next: Self, gap: f32) -> Self {
        self.overlay(next, self.width + gap, 0.);
        self
    }

    fn power(mut self, exponent: Self, em: f32) -> Self {
        let y = -(self.up * 0.68 + exponent.down * 0.54);
        self.overlay(exponent, self.width + em * 0.04, y);
        self
    }

    fn fraction(top: Self, bottom: Self, em: f32) -> Self {
        let mut f = Self::default();
        let width = top.width.max(bottom.width) + em * 0.34;
        let gap = em * 0.06;
        let (x, y) = ((width - top.width) * 0.5, -gap - top.down);
        f.overlay(top, x, y);
        let (x, y) = ((width - bottom.width) * 0.5, gap + bottom.up);
        f.overlay(bottom, x, y);
        f.width = width;
        f.shapes.push(Shape::line_segment(
            [pos2(0., 0.), pos2(width, 0.)],
            Stroke::new((em * 0.05).max(1.), MINT),
        ));
        f
    }

    fn fenced(self, em: f32) -> Self {
        let width = em * 0.31;
        let mut f = Self::default();
        f.overlay(self, width, 0.);
        f.width += width;
        for side in [false, true] {
            let points = (0..=20)
                .map(|i| {
                    let t = i as f32 / 10. - 1.;
                    let x = width * (0.14 + 0.69 * t * t);
                    pos2(
                        if side { f.width - x } else { x },
                        (f.down - f.up) * 0.5 + t * f.height() * 0.45,
                    )
                })
                .collect();
            f.shapes.push(Shape::line(
                points,
                Stroke::new((em * 0.054).max(1.), WHITE),
            ));
        }
        f
    }

    fn radical(self, degree: Option<Self>, em: f32) -> Self {
        let mut f = Self::default();
        let start = degree
            .as_ref()
            .map_or(0., |d| (d.width - em * 0.21).max(0.));
        let shoulder = start + em * 0.55;
        let top = -self.up - em * 0.04;
        let bottom = self.down - em * 0.08;
        f.overlay(self, shoulder + em * 0.08, 0.);
        f.up = -top + em * 0.05;
        if let Some(d) = degree {
            let (x, y) = (start + em * 0.21 - d.width, -em * 0.08 - d.down);
            f.overlay(d, x, y);
        }
        f.shapes.push(Shape::line(
            vec![
                pos2(start, 0.),
                pos2(start + em * 0.13, -em * 0.07),
                pos2(start + em * 0.28, bottom),
                pos2(shoulder, top),
                pos2(f.width, top),
            ],
            Stroke::new((em * 0.05).max(1.), MINT),
        ));
        f
    }
}

fn leaf(ui: &Ui, text: &str, em: f32, variable: bool) -> Formula {
    let font = FontId::new(
        em,
        FontFamily::Name(if variable { "math_italic" } else { "math" }.into()),
    );
    let g = ui.painter().layout_no_wrap(text.into(), font, WHITE);
    let center = g.size().y * 0.5;
    Formula {
        width: g.size().x + if variable { 0.06 * em } else { 0. },
        up: center,
        down: center,
        shapes: vec![Shape::galley(pos2(0., -center), g, WHITE)],
    }
}

fn symbol(op: &str) -> &str {
    match op {
        "*" => "×",
        "-" => "−",
        ">=" => "≥",
        "<=" => "≤",
        "!=" => "≠",
        _ => op,
    }
}

fn layout(ui: &Ui, node: &Expr, em: f32) -> Formula {
    use Expr::*;
    let small = (em * 0.67).max(12.);
    match node {
        Number { literal } => leaf(ui, literal, em, false),
        Identifier { name } => leaf(ui, name, em, name.chars().count() == 1),
        Group { arg } => layout(ui, arg, em).fenced(em),
        Unary { op, arg } => leaf(ui, symbol(op), em, false).then(layout(ui, arg, em), em * 0.05),
        Binary { op, left, right } if op == "^" => {
            layout(ui, left, em).power(layout(ui, right, small), em)
        }
        Binary { op, left, right } => layout(ui, left, em)
            .then(leaf(ui, symbol(op), em, false), em * 0.18)
            .then(layout(ui, right, em), em * 0.18),
        Fraction {
            numerator,
            denominator,
        } => {
            let size = (em * 0.88).max(13.);
            Formula::fraction(
                layout(ui, numerator, size),
                layout(ui, denominator, size),
                em,
            )
        }
        Root { degree, radicand } => {
            layout(ui, radicand, em).radical(degree.as_ref().map(|d| layout(ui, d, small)), em)
        }
        Call { name, arg } => {
            leaf(ui, name, em, false).then(layout(ui, arg, em).fenced(em), em * 0.1)
        }
    }
}

fn numeric(ui: &Ui, kind: Kind, value: &str, em: f32) -> Option<Formula> {
    let digits = |s: &str, size| leaf(ui, &s.replace('-', "−"), size, false);
    match kind {
        Kind::Fraction | Kind::MixedFraction => {
            let (left, right) = value.split_once('/')?;
            let (whole, num) = left.rsplit_once(' ').unwrap_or_else(|| {
                if left.starts_with(['-', '+']) {
                    left.split_at(1)
                } else {
                    ("", left)
                }
            });
            let f = Formula::fraction(digits(num, em * 0.88), digits(right, em * 0.88), em);
            Some(if whole.is_empty() {
                f
            } else {
                digits(whole, em).then(f, em * 0.2)
            })
        }
        Kind::Power | Kind::Scientific => {
            let (base, e) = value.split_once(['^', 'e'])?;
            let p = digits("10", em).power(digits(e, em * 0.67), em);
            Some(if kind == Kind::Scientific {
                digits(&format!("{base} ×"), em).then(p, em * 0.18)
            } else {
                p
            })
        }
        _ => None,
    }
}

pub(super) fn show(ui: &mut Ui, kind: Kind, data: &Output) -> f32 {
    let formula = if let Some(ast) = &data.ast {
        layout(ui, ast, 32.)
    } else if let Some(n) = numeric(ui, kind, &data.value, 30.) {
        n
    } else {
        return 0.;
    };
    let width = ui.available_width();
    let height = (formula.height() + 14.).clamp(54., 128.);
    let at = ui.cursor().min.y;
    ScrollArea::both()
        .id_salt("math_preview")
        .auto_shrink([false, true])
        .max_height(height)
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(
                vec2(width.max(formula.width + 12.), formula.height() + 12.),
                Sense::hover(),
            );
            let shift = rect.left_top().to_vec2()
                + vec2((rect.width() - formula.width) * 0.5, formula.up + 6.);
            for mut shape in formula.shapes {
                shape.translate(shift);
                ui.painter().add(shape);
            }
        });
    let y = ui.cursor().min.y;
    ui.painter().hline(
        ui.cursor().min.x..=ui.cursor().min.x + width,
        y,
        Stroke::new(1., Color32::from_white_alpha(43)),
    );
    ui.add_space(6.);
    ui.cursor().min.y - at
}
