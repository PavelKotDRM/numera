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
}

fn binding(op: &str) -> (u8, u8) {
    match op {
        "+" | "-" => (3, 4),
        "*" | "/" => (5, 6),
        "^" => (9, 9),
        _ => (1, 2),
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
    fn parse(&mut self, min_bp: u8, depth: usize) -> Res<Node> {
        use Token::*;
        if depth > limits::DEPTH {
            return Err(depth_error());
        }
        let mut lhs = match self.take() {
            Number(literal) => self.node(Expr::Number { literal }, 1)?,
            Id(name) => {
                if matches!(self.peek(), Left | SizedLeft) {
                    return Err(Fault::unsupported(crate::tr().unsupported_function(name)));
                }
                self.node(Expr::Identifier { name }, 1)?
            }
            Op(op @ ("+" | "-")) => {
                let rhs = self.parse(7, depth + 1)?;
                let h = 1 + rhs.height;
                self.node(
                    Expr::Unary {
                        op: op.into(),
                        arg: rhs.boxed(),
                    },
                    h,
                )?
            }
            t @ (Left | SizedLeft | Brace | Row) => {
                let arg = self.parse(0, depth + 1)?;
                self.expect(match t {
                    Left => Right,
                    SizedLeft => SizedRight,
                    Row => EndRow,
                    _ => EndBrace,
                })?;
                if t == Row && !matches!(arg.expr, Expr::Binary { .. } | Expr::Unary { .. }) {
                    arg
                } else {
                    let h = 1 + arg.height;
                    self.node(Expr::Group { arg: arg.boxed() }, h)?
                }
            }
            Function(name) => {
                let arg = self.argument(depth)?;
                let h = 1 + arg.height;
                self.node(
                    Expr::Call {
                        name,
                        arg: arg.boxed(),
                    },
                    h,
                )?
            }
            Fraction => {
                let a = self.enclosed(Brace, EndBrace, depth)?;
                let b = self.enclosed(Brace, EndBrace, depth)?;
                let h = 1 + a.height.max(b.height);
                self.node(
                    Expr::Fraction {
                        numerator: a.boxed(),
                        denominator: b.boxed(),
                    },
                    h,
                )?
            }
            t @ (Root | SquareRoot) => {
                let (degree, r) = if t == Root {
                    self.expect(Left)?;
                    let degree = self.parse(0, depth + 1)?;
                    self.expect(Comma)?;
                    let radicand = self.parse(0, depth + 1)?;
                    self.expect(Right)?;
                    (Some(degree), radicand)
                } else {
                    let degree = if self.peek() == &Bracket {
                        Some(self.enclosed(Bracket, EndBracket, depth)?)
                    } else {
                        None
                    };
                    (degree, self.argument(depth)?)
                };
                let h = 1 + r.height.max(degree.as_ref().map_or(0, |n| n.height));
                self.node(
                    Expr::Root {
                        degree: degree.map(Node::boxed),
                        radicand: r.boxed(),
                    },
                    h,
                )?
            }
            _ => return Err(invalid()),
        };
        let mut compared = false;
        while let &Op(op) = self.peek() {
            let (lbp, rbp) = binding(op);
            if lbp < min_bp {
                break;
            }
            if lbp == 1 {
                if compared {
                    return Err(Fault::unsupported(crate::tr().comparison_chain()));
                }
                compared = true;
            }
            self.take();
            let rhs = if op == "^" && self.peek() == &Brace {
                let exponent = self.enclosed(Brace, EndBrace, depth)?;
                if self.peek() == &Op("^") {
                    return Err(Fault::format(crate::tr().double_superscript()));
                }
                exponent
            } else {
                self.parse(rbp, depth + 1)?
            };
            let h = 1 + lhs.height.max(rhs.height);
            lhs = self.node(
                Expr::Binary {
                    op: op.into(),
                    left: lhs.boxed(),
                    right: rhs.boxed(),
                },
                h,
            )?;
        }
        Ok(lhs)
    }
}

pub(super) fn parse(job: &mut Job, source: &str) -> Res<Expr> {
    let stream = lex::tokens(job, source)?;
    // Covers temporary tokens, the tree and recursive localized string buffers.
    let data: usize = stream
        .iter()
        .map(|t| match t {
            Token::Id(s) | Token::Number(s) | Token::Function(s) => s.len(),
            _ => 1,
        })
        .sum();
    job.budget
        .reserve(stream.len() * 1024 + data * limits::DEPTH * 48)?;
    let mut parser = Parser {
        stream,
        pos: 0,
        nodes: 0,
    };
    let root = parser.parse(0, 1)?;
    if parser.peek() != &Token::End {
        return Err(Fault::unsupported(crate::tr().missing_operator()));
    }
    Ok(root.expr)
}
