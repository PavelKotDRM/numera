use super::{lex::Token, *};

struct Node {
    expr: Expr,
    height: usize,
}

impl Node {
    fn boxed(self) -> Box<Expr> {
        Box::new(self.expr)
    }
}

struct Parser {
    stream: Vec<Token>,
    pos: usize,
    nodes: usize,
    integrals: usize,
    spoken: bool,
    latex: bool,
    binding_variable: bool,
}

pub(super) fn binding(op: &str) -> (u8, u8) {
    match op {
        "⇒" | "⇔" | "→" | "←" | "↦" => (1, 1),
        "∨" => (2, 3),
        "∧" => (3, 4),
        "∪" | "△" => (5, 6),
        "∩" | "∖" => (6, 7),
        "+" | "-" | "±" | "∓" => (7, 8),
        "*" | "/" | "×" | "·" | "⊗" => (9, 10),
        "⁄" => (16, 17),
        "^" => (13, 13),
        // In Chinese readings the root suffix closes the degree before a postfix.
        "radical" => (14, 16),
        _ => (4, 5),
    }
}

fn depth_error() -> Fault {
    Fault::limit("depth")
}
fn invalid() -> Fault {
    Fault::format(crate::tr().operands())
}

impl Parser {
    fn peek(&self) -> &Token {
        self.stream.get(self.pos).unwrap_or(&Token::End)
    }
    fn take(&mut self) -> Token {
        let t = self.peek().clone();
        self.pos += 1;
        t
    }
    fn expect(&mut self, t: Token) -> Res<()> {
        if self.take() != t {
            return Err(invalid());
        }
        Ok(())
    }
    fn node(&mut self, expr: Expr, height: usize) -> Res<Node> {
        self.nodes += 1;
        if self.nodes > limits::NODES {
            return Err(Fault::limit("nodes"));
        }
        if height > limits::DEPTH {
            return Err(depth_error());
        }
        Ok(Node { expr, height })
    }
    fn enclosed(&mut self, start: Token, end: Token, depth: usize) -> Res<Node> {
        self.expect(start)?;
        let result = self.parse(0, depth + 1)?;
        self.expect(end)?;
        Ok(result)
    }
    fn argument(&mut self, depth: usize) -> Res<Node> {
        match self.peek() {
            Token::Left => self.enclosed(Token::Left, Token::Right, depth),
            Token::SizedLeft => self.enclosed(Token::SizedLeft, Token::SizedRight, depth),
            Token::Brace => self.enclosed(Token::Brace, Token::EndBrace, depth),
            Token::Row => self.enclosed(Token::Row, Token::EndRow, depth),
            _ => Err(Fault::format(crate::tr().parenthesize())),
        }
    }
    fn primary(&mut self, depth: usize) -> Res<Node> {
        use Token::*;
        let token = self.take();
        // Functions and operators can be passed as values (composition,
        // domain, map). Only a whole, delimited argument is a bare sign.
        let isolated = self.pos >= 2
            && matches!(
                self.stream[self.pos - 2],
                Left | SizedLeft | Comma | Semi | SetOpen | Angle | Bracket
            )
            && matches!(
                self.peek(),
                Right | SizedRight | Comma | Semi | SetClose | EndAngle | EndBracket
            );
        if isolated || self.pos == 1 && self.peek() == &End {
            let symbol = match &token {
                Op(s) => Some(*s),
                SquareRoot => Some("√"),
                Function(name) => Some(name.as_str()),
                Prefix(s) | Quant(s) | Post(s) => Some(*s),
                Differential => Some("ⅆ"),
                _ => None,
            };
            if let Some(symbol) = symbol {
                return self.node(
                    Expr::Symbol {
                        symbol: symbol.into(),
                    },
                    1,
                );
            }
        }
        match token {
            Text(text) => self.node(Expr::Text { text }, 1),
            Number(literal) => self.node(Expr::Number { literal }, 1),
            Id(name) => self.node(Expr::Identifier { name }, 1),
            Symbol(symbol) => self.node(Expr::Symbol { symbol }, 1),
            // A TeX atom scopes scripts without a visible pair of brackets.
            MathOrd => self.enclosed(Brace, EndBrace, depth),
            Op(op @ ("+" | "-" | "±" | "∓")) => self.unary(op, depth),
            Prefix(op) => self.unary(op, depth),
            Large(op) => self.large(op, depth),
            Quant(op) => self.quantifier(op, depth),
            Differentiate(partial, variables) => self.derivative(partial, variables, depth),
            t @ (Left | SizedLeft | Brace | Row | Bracket | Angle | SetOpen) => {
                self.group(t, depth)
            }
            Begin(style) => self.matrix(style, depth, false),
            BeginText(style) => self.matrix(style, depth, true),
            Function(name) => self.function(name, depth),
            Fence(name) => {
                let arg = self.enclosed_after(EndFence(name), depth)?;
                let h = 1 + arg.height;
                let function = self.node(Expr::Identifier { name: name.into() }, 1)?;
                self.node(
                    Expr::Apply {
                        function: function.boxed(),
                        args: vec![arg.expr],
                    },
                    h,
                )
            }
            Bar | Norm => {
                let arg = self.enclosed_after(token.clone(), depth)?;
                let h = 1 + arg.height;
                let name = if token == Bar { "abs" } else { "norm" };
                self.node(
                    Expr::Call {
                        name: name.into(),
                        arg: arg.boxed(),
                    },
                    h,
                )
            }
            Fraction | Binomial => {
                let (a, b) = if self.peek() == &Left {
                    self.take();
                    let a = self.parse(0, depth + 1)?;
                    if !matches!(self.take(), Comma | Semi) {
                        return Err(invalid());
                    }
                    let b = self.parse(0, depth + 1)?;
                    self.expect(Right)?;
                    (a, b)
                } else {
                    (
                        self.enclosed(Brace, EndBrace, depth)?,
                        self.enclosed(Brace, EndBrace, depth)?,
                    )
                };
                let h = 1 + a.height.max(b.height);
                let (a, b) = (a.boxed(), b.boxed());
                self.node(
                    if token == Fraction {
                        Expr::Fraction {
                            numerator: a,
                            denominator: b,
                        }
                    } else {
                        Expr::Binomial { n: a, k: b }
                    },
                    h,
                )
            }
            Root | SquareRoot => self.root(token == Root, depth),
            _ => Err(invalid()),
        }
    }

    fn enclosed_after(&mut self, end: Token, depth: usize) -> Res<Node> {
        let arg = self.parse(0, depth + 1)?;
        self.expect(end)?;
        Ok(arg)
    }

    fn root(&mut self, nth: bool, depth: usize) -> Res<Node> {
        use Token::*;
        let (degree, r) = if nth {
            self.expect(Left)?;
            let d = self.parse(0, depth + 1)?;
            if !matches!(self.take(), Comma | Semi) {
                return Err(invalid());
            }
            (Some(d), self.enclosed_after(Right, depth)?)
        } else {
            let d = if self.peek() == &Bracket {
                Some(self.enclosed(Bracket, EndBracket, depth)?)
            } else {
                None
            };
            (d, self.operand(depth)?)
        };
        let h = 1 + r.height.max(degree.as_ref().map_or(0, |n| n.height));
        self.node(
            Expr::Root {
                degree: degree.map(Node::boxed),
                radicand: r.boxed(),
            },
            h,
        )
    }

    fn operand(&mut self, depth: usize) -> Res<Node> {
        use Token::*;
        match self.peek() {
            Left | SizedLeft | Brace | Row => self.argument(depth),
            _ if self.spoken => self.parse(16, depth + 1),
            _ => self.parse(11, depth + 1),
        }
    }

    fn script(&mut self, depth: usize) -> Res<Node> {
        use Token::*;
        if self.peek() == &Brace {
            self.take();
            let mut args = self.list(EndBrace, depth)?;
            if args.len() == 1 {
                Ok(args.pop().unwrap())
            } else {
                self.collection(CollectionKind::Tuple, args)
            }
        } else {
            self.parse(16, depth + 1)
        }
    }

    fn unary(&mut self, mut op: &str, depth: usize) -> Res<Node> {
        use Token::*;
        if op == "∇" {
            match self.peek() {
                Op("^") => {
                    self.take();
                    let power = self.script(depth)?;
                    if !matches!(power.expr,Expr::Number{literal} if literal=="2") {
                        return Err(invalid());
                    }
                    op = "∇²";
                }
                Op("·" | "*") => {
                    self.take();
                    op = "∇·";
                }
                Op("×") => {
                    self.take();
                    op = "∇×";
                }
                _ => {}
            }
        }
        if op == "∂" && self.peek() == &Sub {
            self.take();
            let index = self.script(depth)?;
            let Expr::Identifier { name } = index.expr else {
                return Err(invalid());
            };
            return self.derivative(true, vec![name], depth);
        }
        let arg = match op {
            _ if self.spoken && !matches!(op, "+" | "-") => self.operand(depth)?,
            "vec" => self.operand(depth)?,
            "¬" if self.peek() == &Brace => self.argument(depth)?,
            "¬" => self.parse(4, depth + 1)?,
            "∇" | "∇·" | "∇×" | "∇²" | "∂" if matches!(self.peek(), Brace | Row) => {
                self.argument(depth)?
            }
            "∇" | "∇·" | "∇×" | "∇²" | "∂" => self.parse(9, depth + 1)?,
            _ => self.parse(11, depth + 1)?,
        };
        let h = 1 + arg.height;
        self.node(
            Expr::Unary {
                op: op.into(),
                arg: arg.boxed(),
            },
            h,
        )
    }

    fn function(&mut self, name: String, depth: usize) -> Res<Node> {
        use Token::*;
        if !lex::function(&name) {
            let mut function = self.node(Expr::Identifier { name }, 1)?;
            if self.peek() == &Sub {
                self.take();
                let index = self.script(depth)?;
                let height = 1 + index.height;
                function = self.node(
                    Expr::Subscript {
                        base: function.boxed(),
                        index: index.boxed(),
                    },
                    height,
                )?;
                // A declared operator may attach its domain before the
                // argument, as in \argmax_{x\in X} f(x).
                if !matches!(
                    self.peek(),
                    Brace
                        | MathOrd
                        | Id(_)
                        | Function(_)
                        | Number(_)
                        | SquareRoot
                        | Fraction
                        | Large(_)
                        | Symbol(_)
                ) {
                    return Ok(function);
                }
            }
            if self.peek() == &Brace {
                self.take();
                let args = self.list(EndBrace, depth)?;
                let h = 1 + function
                    .height
                    .max(args.iter().map(|n| n.height).max().unwrap_or(1));
                return self.node(
                    Expr::Apply {
                        function: function.boxed(),
                        args: args.into_iter().map(|a| a.expr).collect(),
                    },
                    h,
                );
            }
            let arg = self.operand(depth)?;
            let h = 1 + function.height.max(arg.height);
            return self.node(
                Expr::Apply {
                    function: function.boxed(),
                    args: vec![arg.expr],
                },
                h,
            );
        }
        if matches!(self.peek(), Post("′" | "″" | "‴" | "⁗"))
            || self.peek() == &Op("^")
                && matches!(
                    power_accent(&self.stream[self.pos + 1..]),
                    Some(("′" | "″" | "‴" | "⁗", _))
                )
        {
            return self.node(Expr::Symbol { symbol: name }, 1);
        }
        let base = if self.peek() == &Sub && name == "log" {
            self.take();
            Some(self.script(depth)?)
        } else {
            None
        };
        let power = if self.peek() == &Op("^") {
            self.take();
            Some(self.script(depth)?)
        } else {
            None
        };
        let arg = self.operand(depth)?;
        let h = 1 + arg.height;
        let call = if let Some(index) = base {
            let h2 = 1 + index.height;
            let base = self.node(Expr::Identifier { name }, 1)?;
            let sub = self.node(
                Expr::Subscript {
                    base: base.boxed(),
                    index: index.boxed(),
                },
                h2,
            )?;
            self.node(
                Expr::Apply {
                    function: sub.boxed(),
                    args: vec![arg.expr],
                },
                h.max(h2 + 1),
            )?
        } else {
            self.node(
                Expr::Call {
                    name,
                    arg: arg.boxed(),
                },
                h,
            )?
        };
        if let Some(p) = power {
            self.binary(call, "^", p)
        } else {
            Ok(call)
        }
    }
    fn starts(&self) -> bool {
        use Token::*;
        matches!(
            self.peek(),
            Number(_)
                | MathOrd
                | Fence(_)
                | Id(_)
                | Symbol(_)
                | Function(_)
                | Fraction
                | Root
                | SquareRoot
                | Binomial
                | Left
                | SizedLeft
                | Brace
                | Row
                | Bracket
                | Angle
                | SetOpen
                | Begin(_)
                | BeginText(_)
                | Prefix(_)
                | Large(_)
                | Differentiate(..)
                | Quant(_)
                | Bar
                | Norm
        )
    }

    fn derivative(&mut self, partial: bool, variables: Vec<String>, depth: usize) -> Res<Node> {
        let arg = if matches!(
            self.peek(),
            Token::Brace | Token::Row | Token::Left | Token::SizedLeft
        ) && !(self.latex
            && differential::group_continues(&self.stream[self.pos..], false))
        {
            Some(self.argument(depth)?)
        } else if self.starts() || matches!(self.peek(), Token::Op("-" | "+")) {
            Some(self.parse(9, depth + 1)?)
        } else {
            None
        };
        let h = 1 + arg.as_ref().map_or(0, |v| v.height);
        self.node(
            Expr::Derivative {
                partial,
                variables,
                arg: arg.map(Node::boxed),
            },
            h,
        )
    }

    fn large(&mut self, op: &str, depth: usize) -> Res<Node> {
        use Token::*;
        let (mut lower, mut upper) = (None, None);
        loop {
            let slot = match self.peek() {
                Sub => &mut lower,
                Op("^") => &mut upper,
                _ => break,
            };
            if slot.is_some() {
                return Err(invalid());
            }
            self.take();
            *slot = Some(self.script(depth)?);
        }
        if op == "lim" && lower.is_none() && self.peek() == &Left {
            lower = Some(self.argument(depth)?);
        }
        if op == "lim"
            && lower.is_none()
            && matches!(&self.stream[self.pos..], [Id(_), Op("→"), ..])
        {
            let x = self.parse(16, depth + 1)?;
            self.expect(Op("→"))?;
            let to = self.parse(11, depth + 1)?;
            lower = Some(self.binary(x, "→", to)?);
        }
        let integral = symbols::integral(op);
        if integral {
            differential::separate_suffix(&mut self.stream, self.pos, symbols::multiplicity(op));
        }
        let mut differentials = vec![];
        let differential_first =
            integral && differential::variable(&self.stream[self.pos..]).is_some();
        let mut body = if differential_first {
            Some(self.node(
                Expr::Number {
                    literal: "1".into(),
                },
                1,
            )?)
        } else if matches!(self.peek(), Brace | Row)
            && !(self.latex && differential::group_continues(&self.stream[self.pos..], integral))
        {
            Some(self.argument(depth)?)
        } else if self.starts() || matches!(self.peek(), Op("+" | "-")) {
            self.integrals += usize::from(integral);
            let value = self.parse(if integral { 5 } else { 9 }, depth + 1)?;
            self.integrals -= usize::from(integral);
            Some(value)
        } else {
            None
        };
        if integral {
            for _ in 0..symbols::multiplicity(op) {
                if matches!(self.peek(), Op("*" | "·"))
                    && differential::variable(&self.stream[self.pos + 1..]).is_some()
                {
                    self.take();
                }
                let Some((name, n)) = differential::variable(&self.stream[self.pos..]) else {
                    break;
                };
                self.pos += n;
                differentials.push(name);
            }
            if differential_first && let &Op(slash @ ("/" | "⁄")) = self.peek() {
                self.take();
                let denominator = self.parse(11, depth + 1)?;
                body = Some(self.binary(body.ok_or_else(invalid)?, slash, denominator)?);
            }
        }
        let h = 1 + [&lower, &upper, &body]
            .into_iter()
            .filter_map(|n| n.as_ref().map(|n| n.height))
            .max()
            .unwrap_or(0);
        self.node(
            Expr::Large {
                op: op.into(),
                lower: lower.map(Node::boxed),
                upper: upper.map(Node::boxed),
                body: body.map(Node::boxed),
                differentials,
            },
            h,
        )
    }

    fn quantifier(&mut self, op: &str, depth: usize) -> Res<Node> {
        use Token::*;
        let op = if op == "∃" && self.peek() == &Post("!") {
            self.take();
            "∃!"
        } else {
            op
        };
        let binding = if self.peek() == &Brace {
            self.argument(depth)?
        } else {
            let saved = self.binding_variable;
            self.binding_variable = true;
            let binding = self.parse(4, depth + 1)?;
            self.binding_variable = saved;
            binding
        };
        let body = if matches!(self.peek(), Colon | Comma | Semi) {
            self.take();
            Some(if matches!(self.peek(), Brace | Row) {
                self.argument(depth)?
            } else {
                self.parse(0, depth + 1)?
            })
        } else if self.starts() {
            Some(self.parse(0, depth + 1)?)
        } else {
            None
        };
        let h = 1 + binding.height.max(body.as_ref().map_or(0, |n| n.height));
        self.node(
            Expr::Quantifier {
                op: op.into(),
                binding: binding.boxed(),
                body: body.map(Node::boxed),
            },
            h,
        )
    }

    fn list(&mut self, end: Token, depth: usize) -> Res<Vec<Node>> {
        let mut args = vec![];
        loop {
            args.push(self.parse(0, depth + 1)?);
            if self.peek() == &end {
                self.take();
                break;
            }
            if !matches!(self.take(), Token::Comma | Token::Semi) {
                return Err(invalid());
            }
        }
        Ok(args)
    }

    fn collection(&mut self, kind: CollectionKind, items: Vec<Node>) -> Res<Node> {
        let h = 1 + items.iter().map(|n| n.height).max().unwrap_or(0);
        self.node(
            Expr::Collection {
                kind,
                items: items.into_iter().map(|n| n.expr).collect(),
            },
            h,
        )
    }

    fn group(&mut self, t: Token, depth: usize) -> Res<Node> {
        use Token::*;
        let end = match t {
            Left => Right,
            SizedLeft => SizedRight,
            Brace => EndBrace,
            Row => EndRow,
            Angle => EndAngle,
            Bracket => EndBracket,
            SetOpen => SetClose,
            _ => return Err(invalid()),
        };
        if matches!(t, Brace | SetOpen) && self.peek() == &end {
            self.take();
            return self.collection(CollectionKind::Set, vec![]);
        }
        let set_position = self.pos >= 2
            && matches!(self.stream[self.pos - 2], Op(op) if symbols::set_operator(op));
        let mut args = vec![];
        let mut breaks = vec![];
        loop {
            args.push(self.parse(0, depth + 1)?);
            if self.peek() == &end {
                self.take();
                break;
            }
            match self.take() {
                Comma => {}
                Semi => breaks.push(args.len()),
                _ => return Err(invalid()),
            }
        }
        if t == Bracket && !breaks.is_empty() && args.len() > breaks.len() + 1 {
            let h = 1 + args.iter().map(|n| n.height).max().unwrap_or(0);
            let mut rows = vec![];
            let mut row = vec![];
            for (i, n) in args.into_iter().enumerate() {
                if breaks.contains(&i) {
                    rows.push(std::mem::take(&mut row));
                }
                row.push(n.expr);
            }
            rows.push(row);
            return self.table(MatrixStyle::Square, rows, h);
        }
        if t == Brace
            && !breaks.is_empty()
            && args.len() == breaks.len() + 1
            && args
                .iter()
                .all(|n| matches!(&n.expr,Expr::Binary{op,..} if op=="="))
        {
            let h = 1 + args.iter().map(|n| n.height).max().unwrap_or(0);
            let rows = args.into_iter().map(|n| vec![n.expr]).collect();
            return self.table(MatrixStyle::System, rows, h);
        }
        if t == Angle {
            return self.collection(CollectionKind::Vector, args);
        }
        if t == Bracket
            && args.iter().all(|n| {
                matches!(
                    n.expr,
                    Expr::Collection {
                        kind: CollectionKind::Interval,
                        ..
                    }
                )
            })
        {
            let h = args.iter().map(|n| n.height).max().unwrap_or(1);
            let rows = args
                .into_iter()
                .map(|n| match n.expr {
                    Expr::Collection { items, .. } => items,
                    _ => unreachable!(),
                })
                .collect();
            return self.table(MatrixStyle::Square, rows, h);
        }
        if args.len() == 1
            && let Expr::Matrix { style, rows } = &mut args[0].expr
            && matches!(style, MatrixStyle::Plain | MatrixStyle::Aligned)
        {
            let next = match t {
                Left | SizedLeft => Some(MatrixStyle::Round),
                Bracket => Some(MatrixStyle::Square),
                SetOpen if rows.iter().all(|r| r.len() == 1) => Some(MatrixStyle::System),
                SetOpen => Some(MatrixStyle::Curly),
                _ => None,
            };
            if let Some(new) = next {
                *style = new;
                return Ok(args.pop().unwrap());
            }
        }
        if t == Bracket {
            return self.collection(CollectionKind::Interval, args);
        }
        if t == SetOpen || (t == Brace && (args.len() > 1 || set_position)) {
            return self.collection(CollectionKind::Set, args);
        }
        if args.len() > 1 {
            return self.collection(CollectionKind::Tuple, args);
        }
        let arg = args.pop().unwrap();
        if t == Row
            && !matches!(arg.expr, Expr::Binary { .. })
            && !matches!(&arg.expr, Expr::Unary {op,..} if matches!(op.as_str(),"+"|"-"|"±"|"∓"))
        {
            Ok(arg)
        } else {
            let h = 1 + arg.height;
            self.node(Expr::Group { arg: arg.boxed() }, h)
        }
    }

    fn table(&mut self, style: MatrixStyle, rows: Vec<Vec<Expr>>, h: usize) -> Res<Node> {
        if rows.is_empty() || rows[0].is_empty() || rows.iter().any(|r| r.len() != rows[0].len()) {
            return Err(Fault::format(crate::tr().matrix_shape()));
        }
        self.node(Expr::Matrix { style, rows }, h)
    }

    fn matrix(&mut self, style: MatrixStyle, depth: usize, plain: bool) -> Res<Node> {
        use Token::*;
        let mut rows = vec![];
        let mut h = 1;
        loop {
            let mut row = vec![];
            loop {
                let n = self.parse(0, depth + 1)?;
                h = h.max(1 + n.height);
                row.push(n.expr);
                if matches!(self.peek(), Align | Comma) {
                    self.take();
                } else {
                    break;
                }
            }
            rows.push(row);
            match self.take() {
                Finish(s) if !plain && s == style => break,
                Right if plain => break,
                Line | Semi => {
                    if self.peek() == &Finish(style) {
                        self.take();
                        break;
                    }
                }
                _ => return Err(invalid()),
            }
        }
        self.table(style, rows, h)
    }

    fn postfix(&mut self, arg: Node, op: &str) -> Res<Node> {
        let h = arg.height + 1;
        if op == "⃗" {
            return self.node(
                Expr::Unary {
                    op: "vec".into(),
                    arg: arg.boxed(),
                },
                h,
            );
        }
        if let Expr::Postfix { op: ref old, .. } = arg.expr {
            let merged = match (old.as_str(), op) {
                ("!", "!") => Some("!!"),
                ("′", "′") => Some("″"),
                ("″", "′") | ("′", "″") => Some("‴"),
                ("‴", "′") | ("″", "″") | ("′", "‴") => Some("⁗"),
                _ => None,
            };
            if let Some(post) = merged
                && let Expr::Postfix { arg, .. } = arg.expr
            {
                return self.node(
                    Expr::Postfix {
                        op: post.into(),
                        arg,
                    },
                    h - 1,
                );
            }
        }
        self.node(
            Expr::Postfix {
                op: op.into(),
                arg: arg.boxed(),
            },
            h,
        )
    }

    fn binary(&mut self, mut a: Node, op: &str, mut b: Node) -> Res<Node> {
        // A trailing subscript can finish an already raised base (x²₂³).
        // Make its scope explicit before adding another exponent.
        if op == "^" && matches!(&a.expr, Expr::Binary { op, .. } if op == "^") {
            let height = a.height + 1;
            a = self.node(Expr::Group { arg: a.boxed() }, height)?;
        }
        let h = 1 + a.height.max(b.height);
        if op == "radical" {
            if let Expr::Group { arg } = a.expr {
                a.expr = *arg;
            }
            if let Expr::Group { arg } = b.expr {
                b.expr = *arg;
            }
            return self.node(
                Expr::Root {
                    degree: Some(b.boxed()),
                    radicand: a.boxed(),
                },
                h,
            );
        }
        if op == "⁄" {
            if let Expr::Group { arg } = a.expr {
                a.expr = *arg;
            }
            if let Expr::Group { arg } = b.expr {
                b.expr = *arg;
            }
            return self.node(
                Expr::Fraction {
                    numerator: a.boxed(),
                    denominator: b.boxed(),
                },
                h,
            );
        }
        // Named operands can have vector bindings. Their explicit dot,
        // cross and generic multiplication are different operations.
        let op = match (op, vector(&a.expr) || vector(&b.expr)) {
            ("×" | "·", false) if named_product(&a.expr, &b.expr) => op,
            ("·" | "×", false) => "*",
            _ => op,
        };
        self.node(
            Expr::Binary {
                op: op.into(),
                left: a.boxed(),
                right: b.boxed(),
            },
            h,
        )
    }

    fn parse(&mut self, min_bp: u8, depth: usize) -> Res<Node> {
        use Token::*;
        if depth > limits::DEPTH {
            return Err(depth_error());
        }
        let mut lhs = self.primary(depth)?;
        let mut compared = false;
        loop {
            if self.integrals > 0
                && (differential::variable(&self.stream[self.pos..]).is_some()
                    || matches!(self.peek(), Op("*" | "·"))
                        && differential::variable(&self.stream[self.pos + 1..]).is_some())
            {
                break;
            }
            if min_bp <= 15 {
                match self.peek() {
                    Sub if min_bp == 13 => break,
                    Sub => {
                        self.take();
                        let index = self.script(depth)?;
                        let h = 1 + lhs.height.max(index.height);
                        if let Expr::Binary { ref op, .. } = lhs.expr
                            && op == "^"
                        {
                            let Expr::Binary { op, left, right } = lhs.expr else {
                                unreachable!()
                            };
                            let sub = Expr::Subscript {
                                base: left,
                                index: index.boxed(),
                            };
                            lhs = self.node(
                                Expr::Binary {
                                    op,
                                    left: Box::new(sub),
                                    right,
                                },
                                h,
                            )?;
                            continue;
                        }
                        lhs = self.node(
                            Expr::Subscript {
                                base: lhs.boxed(),
                                index: index.boxed(),
                            },
                            h,
                        )?;
                        continue;
                    }
                    &Post(op) => {
                        self.take();
                        lhs = self.postfix(lhs, op)?;
                        continue;
                    }
                    Left | SizedLeft if callable(&lhs.expr) => {
                        let end = if self.take() == Left {
                            Right
                        } else {
                            SizedRight
                        };
                        let args = self.list(end, depth)?;
                        let h = 1 + lhs
                            .height
                            .max(args.iter().map(|a| a.height).max().unwrap_or(0));
                        lhs = self.node(
                            Expr::Apply {
                                function: lhs.boxed(),
                                args: args.into_iter().map(|n| n.expr).collect(),
                            },
                            h,
                        )?;
                        continue;
                    }
                    _ => {}
                }
            }
            let (op, implicit) = match self.peek() {
                &Op(op) => (op, false),
                Symbol(s) if s == "⊥" => ("⊥", false),
                Brace if self.latex && !self.binding_variable => ("*", true),
                Number(_)
                    if self.latex
                        && !self.binding_variable
                        && matches!(
                            &lhs.expr,
                            Expr::Group { .. }
                                | Expr::Postfix { .. }
                                | Expr::Subscript { .. }
                                | Expr::Fraction { .. }
                                | Expr::Root { .. }
                        ) =>
                {
                    ("*", true)
                }
                Number(_) if self.latex && matches!(&lhs.expr,Expr::Binary{op,..} if op=="^") => {
                    ("*", true)
                }
                Id(_) | Function(_) | Fence(_) | Left | SizedLeft | SquareRoot | Fraction
                | MathOrd | Binomial | Begin(_) | BeginText(_) | Large(_) | Angle | Symbol(_)
                    if !self.binding_variable && implicit_product(&lhs.expr, self.peek()) =>
                {
                    ("*", true)
                }
                _ => break,
            };
            let (lbp, rbp) = binding(op);
            if lbp < min_bp {
                break;
            }
            if lbp == 4 {
                if compared
                    && (!chainable(op) || !matches!(&lhs.expr,Expr::Binary{op,..} if chainable(op)))
                {
                    return Err(Fault::unsupported(crate::tr().comparison_chain()));
                }
                compared = true;
            }
            if !implicit {
                self.take();
            }
            if op == "^" {
                // In a reading, compound exponents have their own
                // delimiters. A following postfix belongs to the power as
                // a whole, not to the last word of the exponent (x²!).
                if self.spoken {
                    let rhs = self.operand(depth)?;
                    lhs = self.binary(lhs, op, rhs)?;
                    continue;
                }
                if let Some((post, len)) = power_accent(&self.stream[self.pos..]) {
                    self.pos += len;
                    lhs = self.postfix(lhs, post)?;
                    continue;
                }
                if self.peek() == &Brace {
                    let rhs = self.enclosed(Brace, EndBrace, depth)?;
                    if self.peek() == &Op("^") {
                        return Err(Fault::format(crate::tr().double_superscript()));
                    }
                    lhs = self.binary(lhs, op, rhs)?;
                    continue;
                }
            }
            let rhs = self.parse(rbp, depth + 1)?;
            lhs = self.binary(lhs, op, rhs)?;
        }
        Ok(lhs)
    }
}

fn power_accent(tokens: &[Token]) -> Option<(&'static str, usize)> {
    use Token::*;
    match tokens {
        [
            Brace,
            Left,
            Number(n),
            Right,
            EndBrace,
            Left | SizedLeft,
            ..,
        ] => Some((
            match n.as_str() {
                "1" => "′",
                "2" => "″",
                "3" => "‴",
                "4" => "⁗",
                _ => return None,
            },
            5,
        )),
        [Post(p @ ("′" | "″" | "‴" | "⁗" | "°")), ..] => Some((p, 1)),
        [Brace, Post(p @ ("′" | "″" | "‴" | "⁗" | "°")), EndBrace, ..] => Some((p, 3)),
        [Brace, Post("′"), Post("′"), EndBrace, ..] => Some(("″", 4)),
        [Brace, Post("′"), Post("′"), Post("′"), EndBrace, ..] => Some(("‴", 5)),
        [
            Brace,
            Post("′"),
            Post("′"),
            Post("′"),
            Post("′"),
            EndBrace,
            ..,
        ] => Some(("⁗", 6)),
        [Brace, Op("+" | "-"), EndBrace, ..] | [Op("+" | "-"), EndBrace, ..] => {
            let braced = tokens[0] == Brace;
            Some((
                if tokens[usize::from(braced)] == Op("+") {
                    "⁺"
                } else {
                    "⁻"
                },
                if braced { 3 } else { 1 },
            ))
        }
        _ => None,
    }
}

pub(super) fn chainable(op: &str) -> bool {
    matches!(op, "=" | "!=" | "<" | ">" | "<=" | ">=" | "≈" | "≡")
}

fn callable(e: &Expr) -> bool {
    matches!(e, Expr::Identifier { .. } | Expr::Subscript { .. })
        || matches!(e,Expr::Postfix{op,..} if matches!(op.as_str(),"′"|"″"|"‴"|"⁗"))
}

fn implicit_product(e: &Expr, t: &Token) -> bool {
    match (e, t) {
        (Expr::Identifier { name }, Token::Id(other)) => {
            name.chars().count() == 1 && other.chars().count() == 1
        }
        _ => true,
    }
}

pub(super) fn vector(e: &Expr) -> bool {
    matches!(
        e,
        Expr::Collection {
            kind: CollectionKind::Vector,
            ..
        }
    ) || matches!(e,Expr::Unary{op,..} if matches!(op.as_str(),"vec"|"∇"|"∇×"))
}

/// Values supplied in bindings may be vectors. Preserve a written cross
/// between names, even when the names have no explicit vector accents.
pub(super) fn named_product(a: &Expr, b: &Expr) -> bool {
    fn named(e: &Expr) -> bool {
        match e {
            Expr::Group { arg } => named(arg),
            Expr::Identifier { .. } | Expr::Subscript { .. } | Expr::Apply { .. } => true,
            Expr::Collection {
                kind: CollectionKind::Tuple,
                ..
            } => true,
            _ => false,
        }
    }
    named(a) && named(b)
}

pub(super) fn parse(job: &mut Job, source: &str) -> Res<Expr> {
    let stream = lex::tokens(job, source)?;
    parse_tokens(job, stream)
}

pub(super) fn parse_tokens(job: &mut Job, stream: Vec<Token>) -> Res<Expr> {
    use Token::*;
    let mut stream = differential::normalize(stream)?;
    // The operator itself can be a dictionary entry, without an operand.
    // Recognize only the entire stream here. The regular grammar retains
    // precedence and arity checks for operators used in expressions.
    let operator = match &stream[..] {
        [Prefix("∇"), Op("·" | "*"), End] => Some("∇·"),
        [Prefix("∇"), Op("×"), End] => Some("∇×"),
        [Prefix("∇"), Op("^"), Number(n), End]
        | [Prefix("∇"), Op("^"), Brace, Number(n), EndBrace, End]
            if n == "2" =>
        {
            Some("∇²")
        }
        [Quant("∃"), Post("!"), End] => Some("∃!"),
        [SquareRoot, Bracket, Number(n), EndBracket, End]
        | [
            SquareRoot,
            Bracket,
            Number(n),
            EndBracket,
            Brace,
            EndBrace,
            End,
        ] => match n.as_str() {
            "3" => Some("∛"),
            "4" => Some("∜"),
            _ => None,
        },
        _ => None,
    };
    if let Some(symbol) = operator {
        return Ok(Expr::Symbol {
            symbol: symbol.into(),
        });
    }
    // A standalone repeated mark has no operand to attach to. Collapse it
    // just as we do for the postfix forms f'' and n!!.
    let mark = match &stream[..] {
        [Post("′"), Post("′"), End] => Some("″"),
        [Post("′"), Post("′"), Post("′"), End] => Some("‴"),
        [Post("′"), Post("′"), Post("′"), Post("′"), End] => Some("⁗"),
        [Post("!"), Post("!"), End] => Some("!!"),
        _ => None,
    };
    if let Some(mark) = mark {
        stream = vec![Post(mark), End];
    }
    // Alignment marks immediately before a relation are visual, not column breaks.
    for i in (0..stream.len().saturating_sub(1)).rev() {
        if stream[i] == Align
            && matches!(
                stream[i + 1],
                Op("=" | "<" | ">" | ">=" | "<=" | "≈" | "!=")
            )
        {
            stream.remove(i);
        }
    }
    if stream.len() > limits::TOKENS + 1 {
        return Err(Fault::limit("tokens"));
    }
    let data: usize = stream
        .iter()
        .map(|t| match t {
            Id(s) | Number(s) | Function(s) | Symbol(s) | Text(s) => s.len(),
            Differentiate(_, v) => v.iter().map(String::len).sum(),
            _ => 1,
        })
        .sum();
    job.budget
        .reserve(stream.len() * 1024 + data * limits::DEPTH * 48)?;
    let mut parser = Parser {
        stream,
        pos: 0,
        nodes: 0,
        integrals: 0,
        spoken: job.reverse,
        latex: job.syntax == Syntax::Latex && !job.reverse,
        binding_variable: false,
    };
    let root = parser.parse(0, 1)?;
    if parser.peek() != &End {
        return Err(Fault::unsupported(crate::tr().missing_operator()));
    }
    Ok(root.expr)
}
