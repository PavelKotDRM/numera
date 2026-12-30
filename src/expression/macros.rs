//! A token expander for mathematical LaTeX. No file lookup, shell, TeX
//! interpreter, network, category-code changes or process-wide definitions.
use super::*;
use std::collections::{BTreeMap, VecDeque};
use std::ops::Deref;
use std::rc::Rc;

const DECL: &[&str] = &[
    r"\newcommand",
    r"\renewcommand",
    r"\providecommand",
    r"\DeclareRobustCommand",
    r"\DeclareMathOperator",
    r"\DeclarePairedDelimiter",
    r"\def",
    r"\gdef",
    r"\edef",
    r"\xdef",
    r"\let",
    r"\NewDocumentCommand",
    r"\RenewDocumentCommand",
    r"\ProvideDocumentCommand",
    r"\DeclareDocumentCommand",
    r"\newenvironment",
    r"\renewenvironment",
    r"\NewDocumentEnvironment",
    r"\RenewDocumentEnvironment",
    r"\ProvideDocumentEnvironment",
    r"\DeclareDocumentEnvironment",
    r"\DeclarePairedDelimiterX",
    r"\DeclarePairedDelimiterXPP",
];

pub(crate) fn has_declarations(s: &str) -> bool {
    s.contains('\\') && DECL.iter().any(|d| s.contains(d))
}
pub(super) fn needed(job: &Job, s: &str) -> bool {
    job.opt("macros").is_some()
        || has_declarations(s)
        || job.kind == Kind::Expression
            && s.contains('%')
            && s.match_indices('%').any(|(i, _)| !s[..i].ends_with('\\'))
}

fn invalid() -> Fault {
    Fault::format(crate::tr().macro_syntax())
}
pub(super) fn blocked(name: &str) -> bool {
    matches!(
        name,
        r"\input"
            | r"\include"
            | r"\includegraphics"
            | r"\usepackage"
            | r"\write"
            | r"\openout"
            | r"\openin"
            | r"\read"
            | r"\immediate"
            | r"\special"
            | r"\catcode"
            | r"\csname"
            | r"\endcsname"
            | r"\scantokens"
            | r"\directlua"
            | r"\require"
            | r"\href"
            | r"\url"
            | r"\htmlClass"
            | r"\htmlStyle"
            | r"\htmlData"
    )
}

pub(super) fn known(key: &str) -> bool {
    let Some(s) = key.strip_prefix('\\') else {
        return false;
    };
    matches!(
        s,
        "frac"
            | "dfrac"
            | "tfrac"
            | "sqrt"
            | "binom"
            | "dbinom"
            | "tbinom"
            | "vec"
            | "overrightarrow"
            | "mathbf"
            | "boldsymbol"
            | "mathbb"
            | "begin"
            | "end"
            | "div"
            | "le"
            | "leq"
            | "ge"
            | "geq"
            | "ne"
            | "neq"
            | "approx"
            | "operatorname"
            | "boxed"
            | "fbox"
            | "mathop"
            | "mathrm"
            | "mathit"
            | "text"
            | "left"
            | "right"
            | "quad"
            | "qquad"
            | "limits"
            | "nolimits"
            | "displaystyle"
            | "textstyle"
            | "thinspace"
            | ","
            | ";"
            | ":"
            | "!"
            | "{"
            | "}"
            | "|"
            | "%"
            | "\\"
    ) || matches!(
        s,
        "min"
            | "max"
            | "gcd"
            | "arg"
            | "coth"
            | "Re"
            | "Im"
            | "bar"
            | "overline"
            | "mathsf"
            | "mathcal"
            | "mathtt"
            | "mathfrak"
            | "mathscr"
            | "textrm"
            | "mbox"
    ) || lex::function(s) && !matches!(s, "abs" | "norm" | "tr")
        || symbols::command(s).is_some()
        || identifier::greek(s).is_some()
}

#[derive(Clone, Debug)]
struct Atom {
    value: Rc<str>,
    depth: usize,
    expansion: usize,
    frozen: bool,
    split: bool,
}

impl Atom {
    fn new(s: &str) -> Self {
        Self {
            value: Rc::from(s),
            depth: 0,
            expansion: 0,
            frozen: false,
            split: false,
        }
    }
}
impl Deref for Atom {
    type Target = str;
    fn deref(&self) -> &str {
        &self.value
    }
}

type Atoms = Vec<Atom>;
struct Stream(VecDeque<Atom>);

impl Stream {
    fn new(mut s: &str) -> Res<Self> {
        let mut v = VecDeque::new();
        while let Some(c) = s.chars().next() {
            let mut size = c.len_utf8();
            // String tokens from the linear syntax may contain TeX control
            // words and percent signs. They must never start declarations.
            if c == '"'
                && let Ok((_, rest)) = literal::quoted(s)
            {
                size = s.len() - rest.len();
            }
            if c == '%' {
                s = s.split_once('\n').map_or("", |(_, x)| x.trim_start());
                continue;
            }
            if c == '\\' {
                let t = &s[1..];
                let end = t.len() - t.trim_start_matches(char::is_alphabetic).len();
                size += if end > 0 {
                    end
                } else {
                    t.chars().next().ok_or_else(invalid)?.len_utf8()
                };
                if &s[..size] == r"\text" {
                    let mut rest = &s[size..];
                    if literal::from_tex(&mut rest).is_ok() {
                        let end = s.len() - rest.len();
                        // Keep replacement parameters visible to the expander.
                        if !s[..end]
                            .match_indices('#')
                            .any(|(i, _)| !s[..i].ends_with('\\'))
                        {
                            size = end;
                        }
                    }
                }
            }
            let word = &s[..size];
            if blocked(word) {
                return Err(Fault::unsupported(crate::tr().macro_forbidden(word)));
            }
            if v.len() >= limits::MACRO_TOKENS {
                return Err(Fault::limit("macro_tokens"));
            }
            v.push_back(Atom::new(if c.is_whitespace() { " " } else { word }));
            s = &s[size..];
        }
        Ok(Self(v))
    }
    fn peek(&self) -> Option<&str> {
        self.0.front().map(|a| &**a)
    }
    fn next(&mut self) -> Res<Atom> {
        self.0.pop_front().ok_or_else(invalid)
    }
    fn take(&mut self, s: &str) -> bool {
        if self.peek() == Some(s) {
            self.0.pop_front();
            true
        } else {
            false
        }
    }
    fn blanks(&mut self) {
        while self.take(" ") {}
    }
    fn single(&mut self) -> Res<Atom> {
        self.blanks();
        self.next()
    }
    fn group(&mut self) -> Res<Atoms> {
        self.blanks();
        if !self.take("{") {
            return Err(invalid());
        }
        self.until(&[Atom::new("}")])
    }
    fn arg(&mut self) -> Res<Atoms> {
        self.blanks();
        match self.peek() {
            Some("{") => self.group(),
            Some("}") | None => Err(invalid()),
            _ => Ok(vec![self.next()?]),
        }
    }
    fn optional(&mut self) -> Res<Option<Atoms>> {
        self.blanks();
        self.take("[")
            .then(|| self.until(&[Atom::new("]")]))
            .transpose()
    }
    fn command(&mut self) -> Res<String> {
        let arg = self.arg()?;
        let [word] = arg.as_slice() else {
            return Err(invalid());
        };
        if !word.starts_with('\\')
            || word.len() > 128
            || DECL.contains(&&**word)
            || matches!(
                &**word,
                r"\begingroup" | r"\endgroup" | r"\begin" | r"\end" | r"\global" | r"\relax"
            )
        {
            return Err(invalid());
        }
        Ok(word.to_string())
    }
    fn until(&mut self, end: &[Atom]) -> Res<Atoms> {
        let mut v = vec![];
        let mut depth = 0;
        loop {
            if depth == 0
                && self.0.len() >= end.len()
                && self.0.iter().zip(end).all(|(a, b)| a.value == b.value)
            {
                self.0.drain(..end.len());
                return Ok(v);
            }
            let word = self.next()?;
            match &*word {
                "{" => depth += 1,
                "}" if depth == 0 => return Err(invalid()),
                "}" => depth -= 1,
                _ => {}
            }
            if depth > limits::MACRO_DEPTH {
                return Err(Fault::limit("macro_depth"));
            }
            v.push(word);
        }
    }

    // The final b argument of a document environment captures its body.
    // Leave the matching end marker on the input for normal scope handling.
    fn body(&mut self, env: &str) -> Res<Atoms> {
        let mut result = vec![];
        let mut depth = 0;
        loop {
            let token = self.next()?;
            if matches!(&*token, r"\begin" | r"\end") {
                let name = self.group()?;
                let opening = &*token == r"\begin";
                let same = joined(&name)? == env;
                let marker = std::iter::once(token)
                    .chain([Atom::new("{")])
                    .chain(name)
                    .chain([Atom::new("}")]);
                if same {
                    if opening {
                        depth += 1;
                        if depth > limits::MACRO_DEPTH {
                            return Err(Fault::limit("macro_depth"));
                        }
                    } else if depth > 0 {
                        depth -= 1;
                    } else {
                        for item in marker.rev() {
                            self.0.push_front(item);
                        }
                        return Ok(result);
                    }
                }
                result.extend(marker);
            } else {
                result.push(token);
            }
        }
    }
}

fn joined(v: &[Atom]) -> Res<String> {
    let mut s = String::new();
    let mut control = false;
    let mut previous = false;
    let mut numeric_script = false;
    let mut expansion = 0;
    for a in v {
        // Adjacent commands can otherwise turn \sq2\sq3 into 2^23^2.
        // Keep ordinary runs of digits, including \def\ten{10}, intact.
        let digit = a.len() == 1 && a.as_bytes()[0].is_ascii_digit();
        if digit && numeric_script && expansion != a.expansion {
            s.push('*');
            numeric_script = false;
        }
        numeric_script = digit && (numeric_script || s.ends_with(['^', '_']));
        expansion = a.expansion;
        // A control word must not swallow a following argument. Adjacent
        // single-letter arguments are independent mathematical factors.
        if (control || (a.split || previous) && s.ends_with(char::is_alphabetic))
            && a.starts_with(char::is_alphabetic)
        {
            s.push(' ');
        }
        if s.len() + a.len() > limits::INPUT_BYTES {
            return Err(Fault::limit("formula_bytes"));
        }
        control = a.starts_with('\\') && a.ends_with(char::is_alphabetic);
        previous = a.split;
        s.push_str(a)
    }
    Ok(s)
}

#[derive(Clone)]
enum Arg {
    Required,
    Body,
    Optional {
        open: Atom,
        close: Atom,
        default: Option<Atoms>,
    },
    Flag(Atom),
    Delimited(Atoms),
}
impl Arg {
    fn read(&self, input: &mut Stream, env: Option<&str>) -> Res<Atoms> {
        input.blanks();
        match self {
            Self::Required => input.arg(),
            Self::Body => input.body(env.ok_or_else(invalid)?),
            Self::Optional {
                open,
                close,
                default,
            } => {
                if input.take(open) {
                    input.until(std::slice::from_ref(close))
                } else {
                    default.clone().ok_or_else(invalid)
                }
            }
            Self::Flag(x) => Ok(vec![Atom::new(if input.take(x) {
                r"\BooleanTrue"
            } else {
                r"\BooleanFalse"
            })]),
            Self::Delimited(end) => {
                let mut part = input.until(end)?;
                if part.first().is_some_and(|x| &**x == "{") {
                    let mut group = Stream(part.clone().into());
                    let g = group.group()?;
                    if group.0.is_empty() {
                        part = g
                    }
                }
                Ok(part)
            }
        }
    }
}

#[derive(Default, Clone)]
struct Command {
    prefix: Atoms,
    args: Vec<Arg>,
    body: Atoms,
    paired: bool,
}

fn index(s: &str) -> Res<usize> {
    s.parse::<usize>()
        .ok()
        .filter(|n| (1..=9).contains(n))
        .map(|n| n - 1)
        .ok_or_else(invalid)
}
impl Command {
    fn check(&self) -> Res<()> {
        if self.args.len() > 9 {
            return Err(invalid());
        }
        let mut it = self.body.iter();
        while let Some(a) = it.next() {
            if &**a == "#" {
                let p = it.next().ok_or_else(invalid)?;
                if &**p != "#" && index(p)? >= self.args.len() {
                    return Err(invalid());
                }
            }
        }
        Ok(())
    }
    fn arguments(&self, input: &mut Stream, env: Option<&str>) -> Res<Vec<Atoms>> {
        if self.paired {
            input.blanks();
            if !input.take("*") {
                input.optional()?;
            }
        }
        for word in &self.prefix {
            if !input.take(word) {
                return Err(invalid());
            }
        }
        self.args.iter().map(|x| x.read(input, env)).collect()
    }
    fn replace(&self, args: &[Atoms], allowance: usize) -> Res<Atoms> {
        let mut out = vec![];
        let mut it = self.body.iter();
        while let Some(a) = it.next() {
            if &**a == "#" {
                let p = it.next().ok_or_else(invalid)?;
                if &**p == "#" {
                    out.push(a.clone())
                } else {
                    let arg = args.get(index(p)?).ok_or_else(invalid)?;
                    if out.len() + arg.len() > allowance {
                        return Err(Fault::limit("macro_tokens"));
                    }
                    if let [atom] = arg.as_slice()
                        && atom.len() == 1
                        && atom.as_bytes()[0].is_ascii_alphabetic()
                    {
                        let mut atom = atom.clone();
                        atom.split = true;
                        out.push(atom)
                    } else {
                        out.extend_from_slice(arg)
                    }
                }
            } else {
                out.push(a.clone())
            }
            if out.len() > allowance {
                return Err(Fault::limit("macro_tokens"));
            }
        }
        Ok(out)
    }

    fn latex(input: &mut Stream) -> Res<Vec<Arg>> {
        let Some(count) = input.optional()? else {
            return Ok(vec![]);
        };
        let count = joined(&count)?;
        let n = count.trim().parse::<usize>().map_err(|_| invalid())?;
        if n > 9 {
            return Err(invalid());
        }
        let mut args = vec![Arg::Required; n];
        if let Some(default) = input.optional()? {
            *args.first_mut().ok_or_else(invalid)? = Arg::Optional {
                open: Atom::new("["),
                close: Atom::new("]"),
                default: Some(default),
            };
        }
        Ok(args)
    }

    fn document(spec: Atoms, environment: bool) -> Res<Vec<Arg>> {
        let mut s = Stream(spec.into());
        let mut args = vec![];
        while let Some(a) = s.0.pop_front() {
            let item = match &*a {
                " " | "+" | "!" => continue,
                "m" => Arg::Required,
                "b" if environment && s.0.iter().all(|a| &**a == " ") => Arg::Body,
                "s" => Arg::Flag(Atom::new("*")),
                "t" => Arg::Flag(s.single()?),
                "o" | "O" | "r" | "R" | "d" | "D" => {
                    let (open, close) = if matches!(&*a, "o" | "O") {
                        (Atom::new("["), Atom::new("]"))
                    } else {
                        (s.single()?, s.single()?)
                    };
                    let default = match &*a {
                        "r" => None,
                        "o" | "d" => Some(vec![Atom::new(r"\NoValue")]),
                        _ => Some(s.group()?),
                    };
                    Arg::Optional {
                        open,
                        close,
                        default,
                    }
                }
                _ => return Err(invalid()),
            };
            args.push(item);
            if args.len() > 9 {
                return Err(invalid());
            }
        }
        Ok(args)
    }
    fn plain(input: &mut Stream) -> Res<Self> {
        input.blanks();
        let mut prefix = vec![];
        let mut params: Vec<Atoms> = vec![];
        while input.peek() != Some("{") {
            if input.take("#") {
                if index(&input.next()?)? != params.len() {
                    return Err(invalid());
                }
                params.push(vec![]);
            } else {
                let value = input.next()?;
                if &*value == "}" {
                    return Err(invalid());
                }
                params.last_mut().unwrap_or(&mut prefix).push(value);
            }
        }
        let args = params
            .into_iter()
            .map(|p| {
                if p.is_empty() {
                    Arg::Required
                } else {
                    Arg::Delimited(p)
                }
            })
            .collect();
        Ok(Self {
            prefix,
            args,
            body: input.group()?,
            ..Default::default()
        })
    }
}

type Scope = BTreeMap<String, Rc<Command>>;
struct Expander<'a> {
    job: &'a Job,
    scopes: Vec<Scope>,
    definitions: usize,
    uses: usize,
    tokens: usize,
}

impl Expander<'_> {
    fn lookup(&self, name: &str) -> Option<Rc<Command>> {
        self.scopes.iter().rev().find_map(|s| s.get(name)).cloned()
    }
    fn define(&mut self, name: String, decl: &str, cmd: Command, global: bool) -> Res<()> {
        cmd.check()?;
        self.definitions += 1;
        if self.definitions > limits::MACRO_DEFINITIONS {
            return Err(Fault::limit("macro_definitions"));
        }
        let exists = self.lookup(&name).is_some() || known(&name);
        match decl {
            r"\newcommand"
            | r"\NewDocumentCommand"
            | r"\newenvironment"
            | r"\NewDocumentEnvironment"
            | r"\DeclareMathOperator"
            | r"\DeclarePairedDelimiter"
            | r"\DeclarePairedDelimiterX"
            | r"\DeclarePairedDelimiterXPP"
                if exists =>
            {
                return Err(Fault::conflict("macros", crate::tr().macro_exists(&name)));
            }
            r"\renewcommand"
            | r"\RenewDocumentCommand"
            | r"\renewenvironment"
            | r"\RenewDocumentEnvironment"
                if !exists =>
            {
                return Err(Fault::format(crate::tr().macro_missing(&name)));
            }
            r"\providecommand" | r"\ProvideDocumentCommand" | r"\ProvideDocumentEnvironment"
                if exists =>
            {
                return Ok(());
            }
            _ => {}
        }
        let scope = if global {
            for scope in &mut self.scopes {
                scope.remove(&name);
            }
            &mut self.scopes[0]
        } else {
            self.scopes.last_mut().unwrap()
        };
        scope.insert(name, Rc::new(cmd));
        Ok(())
    }

    fn declare(&mut self, decl: &str, input: &mut Stream, global: bool) -> Res<()> {
        input.blanks();
        if !matches!(decl, r"\def" | r"\gdef" | r"\edef" | r"\xdef" | r"\let") {
            input.take("*");
        }
        if matches!(decl, r"\newenvironment" | r"\renewenvironment")
            || decl.ends_with("DocumentEnvironment")
        {
            let name = joined(&input.group()?)?;
            if name.is_empty() || !name.chars().all(|c| c.is_alphabetic() || c == '*') {
                return Err(invalid());
            }
            let document = decl.ends_with("DocumentEnvironment");
            let args = if document {
                Command::document(input.group()?, true)?
            } else {
                Command::latex(input)?
            };
            let begin = Command {
                args,
                body: input.group()?,
                ..Default::default()
            };
            let end = Command {
                args: if document { begin.args.clone() } else { vec![] },
                body: input.group()?,
                ..Default::default()
            };
            self.define(format!("begin:{name}"), decl, begin, global)?;
            return self.define(format!("end:{name}"), decl, end, global);
        }
        let name = input.command()?;
        let mut cmd = Command::default();
        match decl {
            r"\let" => {
                input.blanks();
                input.take("=");
                let mut other = input.single()?;
                if let Some(old) = self.lookup(&other) {
                    cmd = (*old).clone()
                } else {
                    if other.starts_with('\\') && !known(&other) {
                        return Err(invalid());
                    }
                    other.frozen = true;
                    cmd.body = vec![other];
                }
            }
            r"\def" | r"\gdef" | r"\edef" | r"\xdef" => {
                cmd = Command::plain(input)?;
                if matches!(decl, r"\edef" | r"\xdef") {
                    let stream = Stream(cmd.body.into());
                    cmd.body = self.process(stream, true)?;
                }
            }
            r"\DeclareMathOperator" => {
                let body = input.group()?;
                let label = lex::operator_label(&joined(&body)?);
                identifier::validate(&label)?;
                if blocked(&format!("\\{label}")) {
                    return Err(invalid());
                }
                cmd.body = vec![Atom::new(r"\operatorname"), Atom::new("{")];
                cmd.body.push(Atom::new(&label));
                cmd.body.push(Atom::new("}"));
            }
            r"\DeclarePairedDelimiter"
            | r"\DeclarePairedDelimiterX"
            | r"\DeclarePairedDelimiterXPP" => {
                let wrap = decl.ends_with("XPP");
                let extended = wrap || decl.ends_with('X');
                cmd.paired = true;
                if extended && let Some(n) = input.optional()? {
                    let n = index(joined(&n)?.trim())? + 1;
                    cmd.args = vec![Arg::Required; n]
                } else {
                    cmd.args = vec![Arg::Required]
                }
                if wrap {
                    cmd.body = input.group()?;
                }
                let mut left = input.arg()?;
                let mut right = input.arg()?;
                let after = if wrap { input.group()? } else { vec![] };
                for atom in left.iter_mut().chain(&mut right) {
                    match &**atom {
                        r"\lvert" | r"\rvert" | r"\vert" => *atom = Atom::new("|"),
                        r"\lVert" | r"\rVert" | r"\Vert" => *atom = Atom::new(r"\|"),
                        _ => {}
                    }
                }
                cmd.body.extend(left);
                if extended {
                    cmd.body.extend(input.group()?)
                } else {
                    cmd.body.extend([Atom::new("#"), Atom::new("1")]);
                }
                cmd.body.extend(right);
                cmd.body.extend(after);
                cmd.body.retain(|a| &**a != r"\delimsize");
            }
            _ => {
                cmd.args = if decl.ends_with("DocumentCommand") {
                    Command::document(input.group()?, false)?
                } else {
                    Command::latex(input)?
                };
                cmd.body = input.group()?;
            }
        }
        self.define(
            name,
            decl,
            cmd,
            global || matches!(decl, r"\gdef" | r"\xdef"),
        )
    }
    fn inject(&mut self, input: &mut Stream, mut v: Atoms, depth: usize) -> Res<()> {
        self.uses += 1;
        if self.uses > limits::MACRO_EXPANSIONS {
            return Err(Fault::limit("macro_expansions"));
        }
        self.tokens += v.len();
        if self.tokens > limits::MACRO_TOKENS {
            return Err(Fault::limit("macro_tokens"));
        }
        if depth >= limits::MACRO_DEPTH {
            return Err(Fault::limit("macro_depth"));
        }
        if let [atom] = v.as_mut_slice()
            && atom.len() == 1
            && atom.as_bytes()[0].is_ascii_alphabetic()
        {
            atom.split = true;
        }
        for a in v.iter_mut().rev() {
            a.depth = depth + 1;
            a.expansion = self.uses;
            input.0.push_front(a.clone());
        }
        self.job.budget.check()?;
        Ok(())
    }
    fn process(&mut self, mut input: Stream, edef: bool) -> Res<Atoms> {
        let mut out = vec![];
        let mut close = vec![];
        let mut environments = vec![];
        let mut global = false;
        while let Some(item) = input.0.pop_front() {
            if item.frozen {
                out.push(item);
                continue;
            }
            let depth = item.depth;
            let name = &*item;
            if name == r"\global" {
                input.blanks();
                global = true;
                continue;
            }
            if matches!(name, r"\long" | r"\protected" | r"\relax") {
                input.blanks();
                continue;
            }
            if DECL.contains(&name) {
                if edef {
                    return Err(invalid());
                }
                self.declare(name, &mut input, global)?;
                global = false;
                input.blanks();
                continue;
            }
            if global {
                return Err(invalid());
            }
            if matches!(name, "{" | r"\begingroup") {
                if self.scopes.len() > limits::MACRO_DEPTH {
                    return Err(Fault::limit("macro_depth"));
                }
                self.scopes.push(Scope::new());
                close.push(if name == "{" { "}" } else { r"\endgroup" });
                if name == "{" {
                    out.push(item)
                }
                continue;
            }
            if matches!(name, "}" | r"\endgroup") {
                if close.pop() != Some(name) {
                    return Err(invalid());
                }
                self.scopes.pop();
                if name == "}" {
                    out.push(item)
                }
                continue;
            }
            if !name.starts_with('\\') {
                out.push(item);
                continue;
            }
            if edef && name == r"\noexpand" {
                out.push(input.next()?);
                continue;
            }
            if matches!(name, r"\begin" | r"\end") {
                let env = input.group()?;
                let env_name = joined(&env)?;
                let key = format!("{}:{}", &name[1..], env_name);
                if let Some(cmd) = self.lookup(&key) {
                    if name == r"\begin" {
                        if self.scopes.len() > limits::MACRO_DEPTH {
                            return Err(Fault::limit("macro_depth"));
                        }
                        let args = cmd.arguments(&mut input, Some(&env_name))?;
                        let begin = cmd.replace(&args, limits::MACRO_TOKENS - self.tokens)?;
                        self.inject(&mut input, begin, depth)?;
                        let end = self
                            .lookup(&format!("end:{env_name}"))
                            .ok_or_else(invalid)?;
                        environments.push((env_name, args, end, close.len() + 1));
                        self.scopes.push(Scope::new());
                        close.push(r"\endgroup");
                    } else {
                        let (expected, args, end, level) =
                            environments.pop().ok_or_else(invalid)?;
                        if expected != env_name || close.len() != level {
                            return Err(invalid());
                        }
                        input.0.push_front(Atom::new(r"\endgroup"));
                        let tokens = end.replace(&args, limits::MACRO_TOKENS - self.tokens)?;
                        self.inject(&mut input, tokens, depth)?;
                    }
                } else {
                    out.push(item);
                    out.push(Atom::new("{"));
                    out.extend(env);
                    out.push(Atom::new("}"));
                }
                continue;
            }
            if matches!(
                name,
                r"\IfNoValueTF"
                    | r"\IfValueTF"
                    | r"\IfBooleanTF"
                    | r"\IfNoValueT"
                    | r"\IfValueT"
                    | r"\IfBooleanT"
                    | r"\IfNoValueF"
                    | r"\IfValueF"
                    | r"\IfBooleanF"
            ) {
                let x = joined(&input.arg()?)?;
                let test = if name.starts_with(r"\IfNoValue") {
                    x == r"\NoValue"
                } else if name.starts_with(r"\IfValue") {
                    x != r"\NoValue"
                } else {
                    x == r"\BooleanTrue"
                };
                let yes = if name.contains('T') {
                    input.arg()?
                } else {
                    vec![]
                };
                let no = if name.ends_with('F') {
                    input.arg()?
                } else {
                    vec![]
                };
                self.inject(&mut input, if test { yes } else { no }, depth)?;
                continue;
            }
            if let Some(cmd) = self.lookup(name) {
                if name.ends_with(char::is_alphabetic) {
                    input.blanks()
                }
                let args = cmd.arguments(&mut input, None)?;
                let v = cmd.replace(&args, limits::MACRO_TOKENS - self.tokens)?;
                self.inject(&mut input, v, depth)?;
            } else {
                out.push(item)
            }
        }
        if global || !close.is_empty() || !environments.is_empty() {
            return Err(invalid());
        }
        Ok(out)
    }
}

pub(super) fn expand(job: &Job, source: &str) -> Res<String> {
    let mut expander = Expander {
        job,
        scopes: vec![Scope::new()],
        uses: 0,
        definitions: 0,
        tokens: 0,
    };
    if let Some(s) = job.opt("macros") {
        let rest = expander.process(Stream::new(&literal::normalize_math(s))?, false)?;
        if rest.iter().any(|a| &**a != " ") {
            return Err(Fault::invalid("macros", crate::tr().macro_context()));
        }
    }
    let body = expander.process(Stream::new(source)?, false)?;
    let result = joined(&body)?;
    if result.len() > limits::FORMULA_BYTES {
        return Err(Fault::limit("formula_bytes"));
    }
    if result.trim().is_empty() {
        return Err(invalid());
    }
    Ok(result.trim().to_owned())
}
