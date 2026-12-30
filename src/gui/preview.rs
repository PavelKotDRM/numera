//! Native, offline layout of a validated expression. Coordinates are relative
//! to the math axis, so fraction bars and infix operators line up in a row.
use super::*;
use crate::{CollectionKind, Expr, MatrixStyle, Output};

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
        let y = -(self.up * 0.79 + exponent.down * 0.50).max(em * 0.33);
        self.overlay(exponent, self.width + em * 0.04, y);
        self
    }

    fn scripts(mut self, bottom: Self, top: Option<Self>, em: f32) -> Self {
        let x = self.width + em * 0.04;
        if let Some(t) = top {
            let y = -(self.up * 0.72 + t.down * 0.6);
            self.overlay(t, x, y);
        }
        let y = self.down * 0.68 + bottom.up * 0.56;
        self.overlay(bottom, x, y);
        self
    }

    fn limits(self, bottom: Option<Self>, top: Option<Self>, em: f32) -> Self {
        let width = self
            .width
            .max(bottom.as_ref().map_or(0., |b| b.width))
            .max(top.as_ref().map_or(0., |t| t.width));
        let mut f = Self::default();
        let x = (width - self.width) * 0.5;
        f.overlay(self, x, 0.);
        if let Some(t) = top {
            let (x, y) = ((width - t.width) * 0.5, -f.up - t.down - em * 0.085);
            f.overlay(t, x, y);
        }
        if let Some(b) = bottom {
            let (x, y) = ((width - b.width) * 0.5, f.down + b.up + em * 0.085);
            f.overlay(b, x, y);
        }
        f
    }

    fn integral_limits(self, lo: Option<Self>, hi: Option<Self>, em: f32) -> Self {
        let mut f = Self::default();
        let start = self.width;
        let y_up = self.up;
        let y_down = self.down;
        f.overlay(self, 0., 0.);
        if let Some(top) = hi {
            let y = -y_up + 0.12 * em + top.up * 0.12;
            f.overlay(top, start + em * 0.075, y);
        }
        if let Some(bottom) = lo {
            let y = y_down - 0.1 * em - bottom.down * 0.12;
            f.overlay(bottom, (start - 0.085 * em).max(0.), y);
        }
        f
    }

    fn arrow(mut self, em: f32) -> Self {
        let y = -self.up - em * 0.04;
        let x = self.width.max(em * 0.46);
        let tip = em * 0.13;
        let stroke = Stroke::new((0.045 * em).max(1.), MINT);
        self.shapes
            .push(Shape::line_segment([pos2(0., y), pos2(x, y)], stroke));
        self.shapes.push(Shape::line(
            vec![
                pos2(x - tip, y - tip * 0.7),
                pos2(x, y),
                pos2(x - tip, y + tip * 0.7),
            ],
            stroke,
        ));
        self.up = -y + tip;
        self.width = x;
        self
    }

    fn delimit(self, left: &str, right: &str, em: f32) -> Self {
        if left == "(" && right == ")" {
            return self.fenced(em);
        }
        if left.is_empty() {
            return self;
        }
        let w = em * 0.41;
        let mut f = Self::default();
        f.overlay(self, w, 0.);
        if !right.is_empty() {
            f.width += w;
        }
        let stroke = Stroke::new((em * 0.05).max(1.), WHITE);
        f.up = f.up.max(em * 0.36) + em * 0.065;
        f.down = f.down.max(em * 0.36) + em * 0.065;
        let (a, b) = (-f.up, f.down);
        let mid = (a + b) * 0.5;
        for side in [false, true] {
            if side && right.is_empty() {
                break;
            }
            let at = |x: f32, y: f32| pos2(if side { f.width - w * x } else { w * x }, y);
            let path = match if side { right } else { left } {
                "(" | ")" => (0..=24)
                    .map(|i| {
                        let t = i as f32 / 12. - 1.;
                        at(0.2 + 0.58 * t * t, mid + t * (b - a) * 0.5)
                    })
                    .collect(),
                "⟨" | "⟩" => vec![at(0.9, a), at(0.16, mid), at(0.9, b)],
                "[" | "]" => vec![at(0.86, a), at(0.25, a), at(0.25, b), at(0.86, b)],
                "⌈" | "⌉" => vec![at(0.86, a), at(0.25, a), at(0.25, b)],
                "⌊" | "⌋" => vec![at(0.25, a), at(0.25, b), at(0.86, b)],
                "{" | "}" => {
                    let r = (w * 0.58).min((b - a) * 0.17);
                    vec![
                        at(0.96, a),
                        at(0.6, a + r * 0.22),
                        at(0.48, a + r),
                        at(0.48, mid - r),
                        at(0.36, mid - r * 0.27),
                        at(0.03, mid),
                        at(0.36, mid + r * 0.27),
                        at(0.48, mid + r),
                        at(0.48, b - r),
                        at(0.6, b - r * 0.22),
                        at(0.96, b),
                    ]
                }
                "‖" => {
                    f.shapes
                        .push(Shape::line_segment([at(0.22, a), at(0.22, b)], stroke));
                    vec![at(0.65, a), at(0.65, b)]
                }
                _ => vec![at(0.45, a), at(0.45, b)],
            };
            f.shapes.push(Shape::line(path, stroke));
        }
        f
    }

    fn fraction(top: Self, bottom: Self, em: f32) -> Self {
        let mut f = Self::default();
        let width = top.width.max(bottom.width) + em * 0.34;
        let gap = em * 0.12;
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
        let width = em * 0.37;
        let mut f = Self::default();
        f.overlay(self, width, 0.);
        f.width += width;
        f.up = f.up.max(em * 0.36) + em * 0.055;
        f.down = f.down.max(em * 0.36) + em * 0.055;
        for side in [false, true] {
            let points = (0..=20)
                .map(|i| {
                    let t = i as f32 / 10. - 1.;
                    let x = width * (0.17 + 0.60 * t * t);
                    pos2(
                        if side { f.width - x } else { x },
                        (f.down - f.up) * 0.5 + t * f.height() * 0.50,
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
        let top = -self.up - em * 0.12;
        let bottom = self.down + em * 0.025;
        f.overlay(self, shoulder + em * 0.08, 0.);
        f.up = -top + em * 0.05;
        if let Some(d) = degree {
            // Leave visible air above the check stroke, even at thumbnail size.
            let (x, y) = (start + em * 0.21 - d.width, -em * 0.19 - d.down);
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
    // Fallback fonts have very different lines and ascents. Use the actual
    // ink bounds for large signs and the glyph baseline for variables.
    let ink = if g.mesh_bounds.is_finite() {
        g.mesh_bounds
    } else {
        g.rect
    };
    let baseline = g
        .rows
        .first()
        .and_then(|r| r.glyphs.first().map(|glyph| r.pos.y + glyph.pos.y))
        .unwrap_or(g.size().y * 0.76);
    let centered = matches!(
        text,
        "+" | "−"
            | "±"
            | "∓"
            | "="
            | "≠"
            | "<"
            | ">"
            | "≤"
            | "≥"
            | "≡"
            | "≈"
            | "·"
            | "×"
            | "∪"
            | "∩"
            | "∈"
            | "∉"
            | "⊆"
            | "⊂"
            | "⊇"
            | "⊊"
            | "⊈"
            | "⊃"
            | "⊗"
            | "→"
            | "⇒"
            | "⇔"
            | "∧"
            | "∨"
            | "∑"
            | "∏"
            | "⋃"
            | "⋂"
            | "∞"
            | "∇"
            | "∥"
            | "⊥"
    ) || crate::expression::integral_sign(text);
    let y = if centered {
        -ink.center().y
    } else {
        em * 0.214 - baseline
    };
    let left = (-ink.left()).max(0.);
    Formula {
        width: g.size().x.max(ink.right()) + left + if variable { 0.02 * em } else { 0. },
        up: (-ink.top() - y).max(if centered { em * 0.1 } else { em * 0.27 }),
        down: (ink.bottom() + y).max(if centered { em * 0.1 } else { em * 0.2 }),
        shapes: vec![Shape::galley(pos2(left, y), g, WHITE)],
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

fn sequence(ui: &Ui, args: &[Expr], em: f32) -> Formula {
    let mut f = Formula::default();
    for (i, e) in args.iter().enumerate() {
        if i != 0 {
            f = f.then(leaf(ui, ",", em, false), 0.);
        }
        f = f.then(layout(ui, e, em), if i == 0 { 0. } else { em * 0.2 });
    }
    if args.is_empty() {
        f.up = em * 0.55;
        f.down = em * 0.55;
        f.width = em * 0.16;
    }
    f
}

fn table(ui: &Ui, rows: &[Vec<Expr>], style: MatrixStyle, em: f32) -> Formula {
    let mut widths = vec![0.0_f32; rows[0].len()];
    let mut height = 0.;
    let gap = em * 0.15;
    let mut grid = vec![];
    for row in rows {
        let mut cells = vec![];
        let (mut up, mut down) = (0.0_f32, 0.0_f32);
        for (c, e) in row.iter().enumerate() {
            let cell = layout(ui, e, (em * 0.86).max(12.));
            up = up.max(cell.up);
            down = down.max(cell.down);
            widths[c] = widths[c].max(cell.width);
            cells.push(cell);
        }
        height += up + down + gap;
        grid.push((cells, up, down));
    }
    let mut y = -0.5 * (height - gap);
    let mut f = Formula::default();
    for (row, up, down) in grid {
        let mut x = 0.;
        y += up;
        for (cell, &w) in row.into_iter().zip(&widths) {
            let dx = if matches!(style, MatrixStyle::System | MatrixStyle::Aligned) {
                0.
            } else {
                (w - cell.width) * 0.5
            };
            f.overlay(cell, x + dx, y);
            x += w + em * 0.56;
        }
        y += down + gap;
    }
    let (a, b) = style.fences();
    f.delimit(a, b, em)
}

fn juxtapose(a: &Expr, b: &Expr) -> bool {
    use Expr::*;
    fn factor(e: &Expr) -> bool {
        match e {
            Identifier { name } => name.chars().count() == 1,
            Subscript { base, .. } => factor(base),
            Binary { op, left, .. } if op == "^" => factor(left),
            Binary { op, right, .. } if op == "*" => factor(right),
            _ => false,
        }
    }
    (matches!(a, Number { .. }) || factor(a))
        && (factor(b) || matches!(b, Group { .. } | Call { .. } | Root { .. }))
}

fn layout(ui: &Ui, node: &Expr, em: f32) -> Formula {
    use Expr::*;
    let small = (em * 0.68).max(9.);
    match node {
        Number { literal } => leaf(ui, literal, em, false),
        Text { text } => leaf(ui, &format!("“{text}”"), em, false),
        Identifier { name } => leaf(ui, name, em, name.chars().count() == 1),
        Group { arg } => layout(ui, arg, em).fenced(em),
        Symbol { symbol: s } => leaf(ui, symbol(s), em, false),
        Unary { op, arg } if op == "vec" => layout(ui, arg, em).arrow(em),
        Unary { op, arg } => {
            let mut a = layout(ui, arg, em);
            if matches!(arg.as_ref(),Binary{op:s,..} if s=="+" || s=="-") {
                a = a.fenced(em);
            }
            leaf(ui, symbol(op), em, false).then(a, em * 0.05)
        }
        Subscript { base, index } => {
            layout(ui, base, em).scripts(layout(ui, index, small), None, em)
        }
        Postfix { op, arg } => layout(ui, arg, em).then(leaf(ui, op, em, false), 0.),
        Binary { op, left, right } if op == "^" && matches!(left.as_ref(), Subscript { .. }) => {
            let Subscript { base, index } = left.as_ref() else {
                unreachable!()
            };
            layout(ui, base, em).scripts(
                layout(ui, index, small),
                Some(layout(ui, right, small)),
                em,
            )
        }
        Binary { op, left, right } if op == "^" => {
            layout(ui, left, em).power(layout(ui, right, small), em)
        }
        Binary { op, left, right } if op == "/" => {
            let size = (em * 0.9).max(10.);
            Formula::fraction(layout(ui, left, size), layout(ui, right, size), em)
        }
        Binary { op, left, right } if op == "*" && juxtapose(left, right) => {
            layout(ui, left, em).then(layout(ui, right, em), em * 0.06)
        }
        Binary { op, left, right } => layout(ui, left, em)
            .then(
                leaf(
                    ui,
                    symbol(crate::expression::product_sign(op, left, right)),
                    em,
                    false,
                ),
                em * 0.18,
            )
            .then(layout(ui, right, em), em * 0.18),
        Fraction {
            numerator,
            denominator,
        } => {
            let size = (em * 0.90).max(10.);
            Formula::fraction(
                layout(ui, numerator, size),
                layout(ui, denominator, size),
                em,
            )
        }
        Root { degree, radicand } => {
            layout(ui, radicand, em).radical(degree.as_ref().map(|d| layout(ui, d, small)), em)
        }
        Call { name, arg } if matches!(name.as_str(), "abs" | "norm") => {
            let fence = if name == "abs" { "|" } else { "‖" };
            layout(ui, arg, em).delimit(fence, fence, em)
        }
        Call { name, arg } if name == "det" && matches!(&**arg, Matrix { .. }) => {
            let Matrix { rows, .. } = &**arg else {
                unreachable!()
            };
            table(ui, rows, MatrixStyle::Determinant, em)
        }
        Call { name, arg } => {
            leaf(ui, name, em, false).then(layout(ui, arg, em).fenced(em), em * 0.1)
        }
        Apply { function, args } => {
            if let Identifier { name } = function.as_ref() {
                match (name.as_str(), args.as_slice()) {
                    ("boxed", [v]) => {
                        let pad = 0.19 * em;
                        let mut inner = Formula::default();
                        inner.overlay(layout(ui, v, em), pad, 0.);
                        inner.up += pad;
                        inner.down += pad;
                        inner.width += pad;
                        let bounds =
                            Rect::from_min_max(pos2(0., -inner.up), pos2(inner.width, inner.down));
                        inner.shapes.push(Shape::rect_stroke(
                            bounds,
                            0,
                            Stroke::new((0.045 * em).max(1.), MINT),
                            StrokeKind::Inside,
                        ));
                        return inner;
                    }
                    ("floor", [v]) => return layout(ui, v, em).delimit("⌊", "⌋", em),
                    ("ceiling", [v]) => return layout(ui, v, em).delimit("⌈", "⌉", em),
                    ("openInterval" | "openClosed" | "closedOpen", [_, _]) => {
                        return sequence(ui, args, em).delimit(
                            if name == "closedOpen" { "[" } else { "(" },
                            if name == "openClosed" { "]" } else { ")" },
                            em,
                        );
                    }
                    ("conjugate", [v]) => {
                        let mut inner = layout(ui, v, em);
                        inner.up += 0.12 * em;
                        inner.shapes.push(Shape::line_segment(
                            [pos2(0., -inner.up), pos2(inner.width, -inner.up)],
                            Stroke::new((em * 0.05).max(1.), MINT),
                        ));
                        return inner;
                    }
                    ("inverse", [v]) => {
                        return layout(ui, v, em).power(leaf(ui, "−1", small, false), em);
                    }
                    ("compose", [first, rest @ ..]) => {
                        return rest.iter().fold(layout(ui, first, em), |left, right| {
                            left.then(leaf(ui, "∘", em, false), 0.14 * em)
                                .then(layout(ui, right, em), 0.14 * em)
                        });
                    }
                    ("operator", [Text { text }]) => return leaf(ui, text, em, false),
                    ("lambda", [params @ .., body]) if !params.is_empty() => {
                        let mut vars = sequence(ui, params, em);
                        if params.len() > 1 {
                            vars = vars.fenced(em)
                        }
                        return vars
                            .then(leaf(ui, "↦", em, false), em * 0.2)
                            .then(layout(ui, body, em), em * 0.2);
                    }
                    ("apply", [f, params @ ..]) => {
                        let mut first = layout(ui, f, em);
                        if matches!(f,Apply{function,..} if matches!(&**function,Identifier{name} if name=="lambda" || name=="compose"))
                        {
                            first = first.fenced(em)
                        }
                        return first.then(sequence(ui, params, em).fenced(em), em * 0.09);
                    }
                    ("float64", [v]) => return layout(ui, v, em),
                    ("complex", [re, im]) => {
                        let (op, im) = match im {
                            Unary { op, arg } if op == "-" => ("−", &**arg),
                            v => ("+", v),
                        };
                        return layout(ui, re, em)
                            .then(leaf(ui, op, em, false), 0.16 * em)
                            .then(layout(ui, im, em), 0.16 * em)
                            .then(leaf(ui, "i", em, true), 0.05 * em);
                    }
                    ("list" | "numericList" | "lexicographicList", _) => {
                        return sequence(ui, args, em).delimit("[", "]", em);
                    }
                    ("card", [item]) => return layout(ui, item, em).delimit("|", "|", em),
                    _ => {}
                }
            }
            layout(ui, function, em).then(sequence(ui, args, em).fenced(em), em * 0.08)
        }
        Binomial { n, k } => {
            let mut f = Formula::fraction(layout(ui, n, small), layout(ui, k, small), em);
            f.shapes.pop();
            f.fenced(em)
        }
        Derivative {
            partial,
            variables,
            arg,
        } => {
            let d = if *partial { "∂" } else { "d" };
            let size = (em * 0.88).max(13.);
            let mark = |n: usize| {
                let mut f = leaf(ui, d, size, false);
                if n > 1 {
                    f = f.power(leaf(ui, &n.to_string(), small, false), size);
                }
                f
            };
            let mut top = mark(variables.len());
            let mut after = None;
            if let Some(e) = arg {
                if matches!(e.as_ref(), Binary { op, .. } if op != "^") {
                    after = Some(layout(ui, e, em).fenced(em));
                } else {
                    top = top.then(layout(ui, e, size), em * 0.05);
                }
            }
            let mut bottom = Formula::default();
            for run in variables.chunk_by(|x, y| x == y) {
                let mut v = leaf(ui, &run[0], size, true);
                if run.len() > 1 {
                    v = v.power(leaf(ui, &run.len().to_string(), small, false), size);
                }
                let gap = if bottom.width > 0. { em * 0.13 } else { 0. };
                bottom = bottom.then(mark(1), gap).then(v, em * 0.04);
            }
            let op = Formula::fraction(top, bottom, em);
            if let Some(operand) = after {
                op.then(operand, em * 0.12)
            } else {
                op
            }
        }
        Large {
            op,
            lower,
            upper,
            body,
            differentials,
        } => {
            let lo = lower.as_ref().map(|e| layout(ui, e, small));
            let hi = upper.as_ref().map(|e| layout(ui, e, small));
            let integral = crate::expression::integral_sign(op);
            let mut f = if integral {
                let sign = leaf(ui, op, em * 1.72, false);
                sign.integral_limits(lo, hi, em)
            } else {
                leaf(ui, op, if op == "lim" { em } else { em * 1.45 }, false).limits(lo, hi, em)
            };
            if let Some(e) = body {
                f = f.then(layout(ui, e, em), em * 0.19);
            }
            for d in differentials {
                f = f
                    .then(leaf(ui, "d", em, false), em * 0.22)
                    .then(leaf(ui, d, em, true), em * 0.04);
            }
            f
        }
        Quantifier { op, binding, body } => {
            let mut f = leaf(ui, op, em, false).then(layout(ui, binding, em), em * 0.12);
            if let Some(e) = body {
                f = f
                    .then(leaf(ui, ":", em, false), em * 0.16)
                    .then(layout(ui, e, em), em * 0.19);
            }
            f
        }
        Matrix { style, rows } => table(ui, rows, *style, em),
        Collection { kind, items } => {
            let (a, b) = match kind {
                CollectionKind::Set => ("{", "}"),
                CollectionKind::Vector => ("⟨", "⟩"),
                CollectionKind::Tuple => ("(", ")"),
                CollectionKind::Interval => ("[", "]"),
            };
            sequence(ui, items, em).delimit(a, b, em)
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

pub(super) fn show(ui: &mut Ui, kind: Kind, data: &Output, answer: bool) -> f32 {
    let formula = if answer && let Some(v) = &data.evaluation {
        layout(ui, &v.ast, 32.)
    } else if let Some(ast) = &data.ast {
        layout(ui, ast, 32.)
    } else if let Some(n) = numeric(ui, kind, &data.value, 30.) {
        n
    } else {
        return 0.;
    };
    let width = ui.available_width();
    let height = (formula.height() + 14.).clamp(54., 216.);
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

// Lay out again at a smaller font size, keeping the rasterizer on the
// native pixel grid. Rescale only an unusually long sample at the minimum.
fn fit(ui: &Ui, tree: &Expr, size: Vec2, em: f32, bindings: &str) -> Formula {
    let layout_at = |em: f32| {
        let mut f = layout(ui, tree, em);
        if !bindings.is_empty()
            && let Some(def) = gallery::tree(bindings, Syntax::Latex)
        {
            f = f
                .then(leaf(ui, ",", em, false), 0.03 * em)
                .then(layout(ui, &def, em * 0.88), 0.45 * em);
        }
        f
    };
    let mut f = layout_at(em);
    let factor = |f: &Formula| (size.x / f.width.max(1.)).min(size.y / f.height().max(1.));
    if factor(&f) < 1. {
        f = layout_at((em * factor(&f) * 0.97).max(12.));
    }
    let scale = factor(&f).clamp(0.01, 1.);
    if scale < 1. {
        f.width *= scale;
        f.up *= scale;
        f.down *= scale;
        for shape in &mut f.shapes {
            shape.transform(emath::TSTransform::from_scaling(scale))
        }
    }
    f
}

fn paint(ui: &Ui, area: Rect, formula: Formula, ink: Color32, accent: Color32) {
    let shift =
        area.center().to_vec2() + vec2(-formula.width * 0.5, (formula.up - formula.down) * 0.5);
    let painter = ui.painter().with_clip_rect(area.expand(1.));
    for mut shape in formula.shapes {
        shape.translate(shift);
        if let Shape::Text(t) = &mut shape {
            t.override_text_color = Some(ink);
        } else {
            epaint::shape_transform::adjust_colors(&mut shape, move |c| {
                if *c == WHITE {
                    *c = ink
                } else if *c == MINT {
                    *c = accent
                }
            });
        }
        painter.add(shape);
    }
}
pub(super) fn thumbnail(ui: &Ui, area: Rect, tree: &Expr, em: f32, binding: &str) {
    let p = colors(ui);
    paint(
        ui,
        area,
        fit(ui, tree, area.size(), em, binding),
        p.ink,
        p.accent,
    )
}

pub(super) fn sample_button(ui: &mut Ui, source: &str, kind: Kind, selected: bool) -> Response {
    let p = colors(ui);
    // Measure the actual exponent and coefficient before reserving space.
    // Both vary with the installed font and the display scale.
    let number = numeric(ui, kind, source, 19.);
    let min: f32 = if kind == Kind::Fraction { 66. } else { 90. };
    let size = number.as_ref().map_or(vec2(min, 46.), |f| {
        vec2(
            min.max(f.width.ceil() + 16.),
            46f32.max(f.height().ceil() + 10.),
        )
    });
    let (r, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            ui.is_enabled(),
            format!("{} · {source}", labels::kind(kind)),
        )
    });
    let active = selected || response.hovered() || response.has_focus();
    let ink = if active { p.accent } else { p.ink };
    ui.painter().rect(
        r,
        10,
        if active { p.tint } else { p.panel },
        Stroke::new(1., if active { p.accent } else { p.line }),
        StrokeKind::Inside,
    );
    let area = r.shrink2(vec2(7., 4.));
    if let Some(f) = number {
        paint(ui, area, f, ink, ink);
    } else if let Some(e) = gallery::tree(source, Syntax::detect(kind, source)) {
        paint(ui, area, fit(ui, &e, area.size(), 18., ""), ink, ink)
    } else {
        ui.painter().text(
            area.center(),
            Align2::CENTER_CENTER,
            labels::kind(kind),
            FontId::proportional(14.),
            ink,
        );
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}
