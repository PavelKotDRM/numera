//! Offline evaluator. All substitutions are parsed as bounded expressions.
use super::*;
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::{cmp::Ordering, collections::BTreeMap};

mod algebra;
mod calculus;
mod content;
mod functions;
mod logic;
mod presentation;
mod scalar;
mod symbolic;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rational {
    n: BigInt,
    d: BigInt,
}

impl Rational {
    fn new(mut n: BigInt, mut d: BigInt) -> Res<Self> {
        if d.is_zero() {
            return Err(Fault::undefined(crate::tr().division_zero()));
        }
        if d.is_negative() {
            n = -n;
            d = -d;
        }
        let g = n.gcd(&d);
        n /= &g;
        d /= &g;
        if n.bits().max(d.bits()) > limits::COMPONENT_BITS {
            return Err(Fault::limit("component_bits"));
        }
        Ok(Self { n, d })
    }
    fn literal(job: &Job, s: &str) -> Res<Self> {
        let v = Number::parse(s, job.lang, job.mode, false)?;
        let d = BigInt::from(10).pow(v.fraction.len() as u32);
        let n = format!("{}{}", v.whole, v.fraction)
            .parse::<BigInt>()
            .map_err(|_| Fault::format(crate::tr().invalid_literal()))?;
        Self::new(n, d)
    }

    fn apply(self, op: &str, r: Self) -> Res<Self> {
        match op {
            "+" => Self::new(self.n * &r.d + r.n * &self.d, self.d * r.d),
            "-" => Self::new(self.n * &r.d - r.n * &self.d, self.d * r.d),
            "*" => Self::new(self.n * r.n, self.d * r.d),
            "/" => Self::new(self.n * r.d, self.d * r.n),
            "^" => {
                if !r.d.is_one() {
                    return Err(unsupported());
                }
                let p =
                    r.n.abs()
                        .to_u32()
                        .filter(|p| *p <= limits::EXPONENT)
                        .ok_or_else(|| Fault::limit("evaluation_exponent"))?;
                if p == 0 && self.n.is_zero() {
                    return Err(Fault::undefined(crate::tr().undefined_power()));
                }
                // Components are already relatively prime. Reject excessive powers before allocating.
                let bits = self.n.bits().max(self.d.bits());
                if bits.saturating_sub(1) * u64::from(p) >= limits::COMPONENT_BITS {
                    return Err(Fault::limit("component_bits"));
                }
                let (n, d) = if r.n.is_negative() {
                    (self.d, self.n)
                } else {
                    (self.n, self.d)
                };
                Self::new(n.pow(p), d.pow(p))
            }
            _ => Err(unsupported()),
        }
    }
}

fn domain() -> Fault {
    Fault::undefined(crate::tr().math_domain())
}
fn unsupported() -> Fault {
    Fault::unsupported(crate::tr().math_unavailable())
}
fn unbound(s: &str) -> Fault {
    Fault::unsupported(crate::tr().math_unbound(s))
}
fn bounds() -> Fault {
    Fault::unsupported(crate::tr().math_bounds())
}
fn convergence() -> Fault {
    Fault::unsupported(crate::tr().math_convergence())
}
fn dimensions() -> Fault {
    Fault::undefined(crate::tr().math_dimensions())
}
fn bad_binding() -> Fault {
    Fault::invalid("bindings", crate::tr().math_bindings())
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Exact(Rational),
    Real(f64),
    Infinity(i8),
    Truth(bool),
    Vector(Vec<Value>),
    Matrix(Vec<Vec<Value>>),
    Set(Vec<Value>),
    List(Vec<Value>),
    Literal(String),
    Open(Box<Value>, Box<Value>, bool, bool),
    Interval(Box<Value>, Box<Value>),
    Domain(String),
    Formula { expr: Box<Expr>, approximate: bool },
    Solution(Vec<(String, Value)>),
    Complex(f64, f64),
}

#[derive(Clone)]
struct Definition {
    parameters: Vec<String>,
    expr: Expr,
}

struct Engine<'a> {
    job: &'a Job,
    vars: Vec<(String, Value)>,
    defs: BTreeMap<String, Definition>,
    active: Vec<String>,
    coordinates: Vec<String>,
    symbolic: usize,
    alternate_sign: bool,
    steps: usize,
    depth: usize,
}

fn names(input: &str) -> Option<Vec<String>> {
    let mut list = vec![];
    for s in input.split(',').map(str::trim) {
        if identifier::validate(s).is_err() || lex::reserved(s) || list.iter().any(|v| v == s) {
            return None;
        }
        list.push(s.to_string());
    }
    Some(list)
}

// A binding has one lookup key whether it was written x₂, x_2 or x_{2}.
fn index_key(name: &str, index: &Expr) -> String {
    format!("{name}_{}", canonical(index))
}

fn definition_key(job: &mut Job, raw: &str) -> Res<String> {
    if identifier::validate(raw).is_ok() && !lex::reserved(raw) {
        return Ok(raw.to_owned());
    }
    let node = parser::parse(job, raw).map_err(|_| bad_binding())?;
    match &node {
        Expr::Identifier { name } => Ok(name.clone()),
        Expr::Subscript { base, index }
            if let Expr::Identifier { name } = &**base
                && matches!(**index, Expr::Number { .. } | Expr::Identifier { .. }) =>
        {
            Ok(index_key(name, index))
        }
        _ => Err(bad_binding()),
    }
}

fn definitions(job: &mut Job) -> Res<BTreeMap<String, Definition>> {
    let mut defs = BTreeMap::new();
    let Some(text) = job.opt("bindings").map(str::to_owned) else {
        return Ok(defs);
    };
    let mut level = 0i32;
    let mut start = 0;
    for (pos, c) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ';')))
    {
        match c {
            '(' | '[' | '{' | '⟨' | '⦃' => level += 1,
            ')' | ']' | '}' | '⟩' | '⦄' => level -= 1,
            ';' if level == 0 => {
                let (lhs, rhs) = text[start..pos].split_once('=').ok_or_else(bad_binding)?;
                start = pos + 1;
                let (name, parameters) = if let Some((name, rest)) = lhs.trim().split_once('(') {
                    (
                        name.trim(),
                        names(rest.strip_suffix(')').ok_or_else(bad_binding)?)
                            .ok_or_else(bad_binding)?,
                    )
                } else {
                    (lhs.trim(), vec![])
                };
                if defs.len() >= limits::FIELDS {
                    return Err(Fault::limit("context_fields"));
                }
                let saved = job.syntax;
                let reverse = job.reverse;
                job.syntax = Syntax::Latex;
                job.reverse = false;
                let key = definition_key(job, name);
                let parsed = parser::parse(job, &engine::normalize_formula(rhs));
                job.syntax = saved;
                job.reverse = reverse;
                let name = key?;
                if defs.contains_key(&name) {
                    return Err(bad_binding());
                }
                let expr = parsed?;
                defs.insert(name, Definition { parameters, expr });
            }
            _ => {}
        }
        if level < 0 {
            return Err(bad_binding());
        }
    }
    if level != 0 {
        return Err(bad_binding());
    }
    Ok(defs)
}

impl Engine<'_> {
    fn step(&mut self) -> Res<()> {
        self.steps += 1;
        if self.steps > limits::EVALUATION_STEPS {
            return Err(Fault::limit("evaluation_steps"));
        }
        self.job.budget.check()?;
        Ok(())
    }

    fn scoped<T>(
        &mut self,
        bindings: impl IntoIterator<Item = (String, Value)>,
        eval: impl FnOnce(&mut Self) -> Res<T>,
    ) -> Res<T> {
        let prev = self.vars.len();
        self.vars.extend(bindings);
        let result = eval(self);
        self.vars.truncate(prev);
        result
    }

    fn symbolic(&mut self, arg: &Expr) -> Res<Value> {
        let mut names = vec![];
        symbolic::variables(arg, &mut names);
        if names.iter().all(|n| {
            matches!(n.as_str(), "e" | "π" | "pi")
                || self.defs.contains_key(n)
                || self.vars.iter().any(|(s, _)| s == n)
        }) {
            return self.eval(arg);
        }
        self.symbolic += 1;
        let result = self.eval(arg);
        self.symbolic -= 1;
        result
    }

    fn id(&mut self, name: &str) -> Res<Value> {
        if let Some((_, v)) = self.vars.iter().rev().find(|(k, _)| k == name) {
            return Ok(v.clone());
        }
        if self.defs.contains_key(name) {
            return self.apply(name, vec![]);
        }
        match name {
            "π" | "pi" | "e" if self.symbolic > 0 => symbolic::formula(symbolic::id(name)),
            "π" | "pi" => Ok(Value::Real(std::f64::consts::PI)),
            "e" => Ok(Value::Real(std::f64::consts::E)),
            "eulergamma" => Ok(Value::Real(std::f64::consts::EULER_GAMMA)),
            "NaN" => Err(domain()),
            "emptyList" | "emptyRow" | "emptyMultiset" => Ok(Value::List(vec![])),
            _ if self.symbolic > 0 => symbolic::formula(symbolic::id(name)),
            _ => Err(unbound(name)),
        }
    }

    fn apply(&mut self, name: &str, args: Vec<Value>) -> Res<Value> {
        let def = self.defs.get(name).ok_or_else(|| unbound(name))?;
        if args.len() != def.parameters.len() {
            return Err(bad_binding());
        }
        if self.active.iter().any(|s| s == name) {
            return Err(Fault::invalid("bindings", crate::tr().math_recursion()));
        }
        self.active.push(name.into());
        let def = def.clone();
        let result = self.scoped(def.parameters.into_iter().zip(args), |this| {
            this.eval(&def.expr)
        });
        self.active.pop();
        result
    }

    fn eval(&mut self, node: &Expr) -> Res<Value> {
        self.step()?;
        if self.depth >= limits::DEPTH + 12 {
            return Err(Fault::limit("depth"));
        }
        self.depth += 1;
        let result = self.visit(node);
        self.depth -= 1;
        if let Ok(value) = &result
            && value.cells() > limits::SYMBOLIC_NODES
        {
            return Err(Fault::limit("symbolic_nodes"));
        }
        result
    }

    fn visit(&mut self, node: &Expr) -> Res<Value> {
        use Expr::*;
        match node {
            Number { literal } => Ok(Value::Exact(Rational::literal(self.job, literal)?)),
            Text { text } => Ok(Value::Literal(text.clone())),
            Identifier { name } => self.id(name),
            Symbol { symbol } => Value::constant(symbol),
            Group { arg } => self.eval(arg),
            Unary { op, arg } => match op.as_str() {
                "+" | "vec" => self.eval(arg),
                "-" => self.eval(arg)?.neg(),
                "±" | "∓" => {
                    let a = self.eval(arg)?;
                    if (op == "∓") ^ self.alternate_sign {
                        a.neg()
                    } else {
                        Ok(a)
                    }
                }
                "¬" => Ok(Value::Truth(!self.eval(arg)?.truth()?)),
                "∇" | "∇·" | "∇×" | "∇²" => self.nabla(op, arg),
                "∂" => self.prime(arg, 1, None),
                _ => Err(unsupported()),
            },
            Binary { op, left, right } => self.infix(op, left, right),
            Fraction {
                numerator,
                denominator,
            } => self.infix("/", numerator, denominator),
            Root { degree, radicand } => {
                let d = if let Some(degree) = degree {
                    self.eval(degree)?.index()?
                } else {
                    2
                };
                let base = self.eval(radicand)?;
                let result = base.clone().root(d)?;
                if self.symbolic > 0
                    && matches!(base, Value::Exact(_))
                    && matches!(result, Value::Real(_))
                {
                    return symbolic::root(base, d);
                }
                Ok(result)
            }
            Call { name, arg } => self.function(name, arg),
            Apply { function, args } => self.application(function, args),
            Postfix { op, arg } => match op.as_str() {
                "!" | "!!" => self.eval(arg)?.factorial(op.len()),
                "°" => Value::real(self.eval(arg)?.float()?.to_radians()),
                _ => self.prime(arg, functions::prime_order(op)?, None),
            },
            Binomial { n, k } => self.eval(n)?.choose(self.eval(k)?),
            Subscript { base, index } => self.index(base, index),
            Collection { kind, items } => {
                let mut values = Vec::with_capacity(items.len());
                let mut cells = 1;
                for e in items {
                    let value = self.eval(e)?;
                    cells += value.cells();
                    if cells > limits::SYMBOLIC_NODES {
                        return Err(Fault::limit("symbolic_nodes"));
                    }
                    values.push(value);
                }
                match kind {
                    CollectionKind::Set => Value::set(values),
                    CollectionKind::Interval if values.len() == 2 => Ok(Value::Interval(
                        Box::new(values[0].clone()),
                        Box::new(values[1].clone()),
                    )),
                    _ => Value::vector(values),
                }
            }
            Matrix { style, rows } => self.matrix(*style, rows),
            Quantifier { op, binding, body } => {
                self.quantify(op, binding, body.as_deref().ok_or_else(bounds)?)
            }
            Large {
                op,
                lower,
                upper,
                body,
                differentials,
            } => {
                let arg = body.as_deref().ok_or_else(bounds)?;
                match op.as_str() {
                    "lim" => self.limit(lower.as_deref().ok_or_else(bounds)?, arg),
                    "∑" | "∏" | "⋃" | "⋂" => self.series(
                        op,
                        lower.as_deref().ok_or_else(bounds)?,
                        upper.as_deref(),
                        arg,
                    ),
                    _ => self.integrate(op, lower.as_deref(), upper.as_deref(), arg, differentials),
                }
            }
            Derivative {
                arg,
                variables,
                partial,
            } => self.differentiate(arg.as_deref().ok_or_else(bounds)?, variables, *partial),
        }
    }

    fn infix(&mut self, op: &str, left: &Expr, right: &Expr) -> Res<Value> {
        if parser::chainable(op) && matches!(left,Expr::Binary{op,..} if parser::chainable(op)) {
            // Read a ≤ b < c as two relations with a shared middle value.
            // Explicit parentheses are Expr::Group and stop the chain.
            let mut relations = vec![(op, right)];
            let mut first = left;
            while let Expr::Binary { op, left, right } = first
                && parser::chainable(op)
            {
                relations.push((op.as_str(), right.as_ref()));
                first = left;
            }
            let mut a = self.eval(first)?;
            for (op, next) in relations.into_iter().rev() {
                let b = self.eval(next)?;
                if !a.binary(op, b.clone())?.truth()? {
                    return Ok(Value::Truth(false));
                }
                a = b;
            }
            return Ok(Value::Truth(true));
        }
        let lhs = self.eval(left)?;
        if matches!(op, "∈" | "∉")
            && let Expr::Collection {
                kind: CollectionKind::Tuple,
                items,
            } = right
            && let [a, b] = items.as_slice()
        {
            let (lo, hi) = (self.eval(a)?, self.eval(b)?);
            let inside = lo.compare(&lhs)?.is_lt() && hi.compare(&lhs)?.is_gt();
            return Ok(Value::Truth(inside == (op == "∈")));
        }
        if op == "^"
            && matches!(lhs, Value::Matrix(_))
            && matches!(right,Expr::Identifier{name} if name=="T")
        {
            return lhs.transpose();
        }
        if matches!(
            (&lhs, op),
            (Value::Truth(false), "∧") | (Value::Truth(true), "∨")
        ) {
            return Ok(lhs);
        }
        if op == "⇒" && lhs == Value::Truth(false) {
            return Ok(Value::Truth(true));
        }
        let rhs = self.eval(right)?;
        if matches!(op, "±" | "∓") {
            return lhs.binary(
                if (op == "∓") ^ self.alternate_sign {
                    "-"
                } else {
                    "+"
                },
                rhs,
            );
        }
        lhs.binary(op, rhs)
    }
}

fn paired_signs(e: &Expr) -> bool {
    let mut found =
        matches!(e,Expr::Unary{op,..}|Expr::Binary{op,..} if matches!(op.as_str(),"±"|"∓"));
    e.children(|child| found = found || paired_signs(child));
    found
}

pub(super) fn evaluate(job: &mut Job, node: &Expr) -> Res<Answer> {
    let defs = definitions(job)?;
    let coordinates = if let Some(s) = job.opt("variables") {
        names(s).ok_or_else(|| Fault::invalid("variables", crate::tr().ask_variables()))?
    } else {
        vec![]
    };
    let mut engine = Engine {
        job,
        vars: vec![],
        defs,
        active: vec![],
        coordinates,
        symbolic: 0,
        alternate_sign: false,
        steps: 0,
        depth: 0,
    };
    let mut result = engine.eval(node)?;
    if paired_signs(node) || engine.defs.values().any(|d| paired_signs(&d.expr)) {
        engine.alternate_sign = true;
        let other = engine.eval(node)?;
        if result != other {
            result = Value::set(vec![result, other])?;
        }
    }
    let mut answer = Answer::value(result.show());
    answer.evaluation = result.presentation(engine.job);
    if result.approximate() {
        answer.text = format!("≈ {}", answer.value);
        answer.rule("math.approximate");
    } else if matches!(result, Value::Exact(_)) {
        answer.rule("math.rational");
    } else if result.has_formula() {
        answer.rule("math.symbolic");
    }
    Ok(answer)
}
