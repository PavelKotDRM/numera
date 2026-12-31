//! Content vocabulary and OpenMath dictionary bindings. CD names take
//! part in operator identity. A local symbol named "plus" is not arith1.plus.
use super::*;

pub(super) const NAMES: &str =
    "cn semantics ci csymbol bvar apply bind share cerror cbytes cs sep domainofapplication
condition uplimit lowlimit degree momentabout logbase piecewise piece otherwise reln fn declare
interval inverse ident domain codomain image ln log moment lambda compose quotient divide minus
power rem root factorial abs conjugate arg real imaginary floor ceiling exp max min plus times
gcd lcm and or xor not implies equivalent forall exists eq gt lt geq leq neq approx factorof
tendsto int diff partialdiff divergence grad curl laplacian set list union intersect
cartesianproduct in notin notsubset notprsubset setdiff subset prsubset card sum product limit
sin cos tan sec csc cot sinh cosh tanh sech csch coth arcsin arccos arctan arccosh arccot
arccoth arccsc arccsch arcsec arcsech arcsinh arctanh mean sdev variance median mode vector
matrix matrixrow determinant transpose selector vectorproduct scalarproduct outerproduct
integers reals rationals naturalnumbers complexes primes emptyset exponentiale imaginaryi
notanumber true false pi eulergamma infinity";

pub(super) fn known(s: &str) -> bool {
    NAMES.split_ascii_whitespace().any(|name| name == s)
}

// Native operators that can also occur as ordinary function names. A
// different number of arguments is a local call, e.g. floor(x, precision).
pub(super) fn fixed_arity(name: &str) -> Option<usize> {
    match name {
        "quotient" | "rem" | "factorof" | "notprsubset" | "complex" | "polar" | "map"
        | "suchthat" | "listMap" | "listSuchThat" | "cons" | "append" | "restriction" => Some(2),
        "floor" | "ceiling" | "arg" | "real" | "imaginary" | "conjugate" | "sech" | "csch"
        | "coth" | "arccosh" | "arcsinh" | "arctanh" | "arccoth" | "arcsech" | "arccsch"
        | "arccot" | "arcsec" | "arccsc" | "card" | "ident" | "inverse" | "domain" | "codomain"
        | "first" | "reverse" | "rest" | "transpose" | "determinant" | "factorial" | "not" => {
            Some(1)
        }
        _ => None,
    }
}

pub(super) fn operator(s: &str) -> bool {
    known(s)
        && !matches!(
            s,
            "cn" | "semantics"
                | "ci"
                | "csymbol"
                | "bvar"
                | "apply"
                | "bind"
                | "share"
                | "cerror"
                | "cbytes"
                | "cs"
                | "sep"
                | "domainofapplication"
                | "condition"
                | "uplimit"
                | "lowlimit"
                | "degree"
                | "momentabout"
                | "logbase"
                | "piecewise"
                | "piece"
                | "otherwise"
                | "reln"
                | "fn"
                | "declare"
                | "interval"
                | "lambda"
                | "set"
                | "list"
                | "vector"
                | "matrix"
                | "matrixrow"
        )
}
pub(super) fn constant(s: &str) -> Option<&'static str> {
    Some(match s {
        "infinity" => "∞",
        "emptyset" => "∅",
        "reals" => "ℝ",
        "integers" => "ℤ",
        "rationals" => "ℚ",
        "naturalnumbers" => "ℕ",
        "complexes" => "ℂ",
        "primes" => "ℙ",
        "true" => "⊤",
        "false" => "⊥",
        "pi" => "π",
        "exponentiale" => "e",
        "imaginaryi" => "ⅈ",
        "eulergamma" => "eulergamma",
        "notanumber" => "NaN",
        _ => return None,
    })
}

pub(super) const INFIX: &[(&str, &str)] = &[
    ("plus", "+"),
    ("minus", "-"),
    ("times", "*"),
    ("divide", "/"),
    ("power", "^"),
    ("eq", "="),
    ("neq", "!="),
    ("approx", "≈"),
    ("lt", "<"),
    ("gt", ">"),
    ("leq", "<="),
    ("geq", ">="),
    ("union", "∪"),
    ("intersect", "∩"),
    ("in", "∈"),
    ("notin", "∉"),
    ("subset", "⊆"),
    ("prsubset", "⊊"),
    ("notsubset", "⊈"),
    ("setdiff", "∖"),
    ("tendsto", "→"),
    ("and", "∧"),
    ("or", "∨"),
    ("implies", "⇒"),
    ("equivalent", "⇔"),
    ("scalarproduct", "·"),
    ("vectorproduct", "×"),
    ("outerproduct", "⊗"),
];
pub(super) fn infix(name: &str) -> Option<&'static str> {
    INFIX.iter().find(|p| p.0 == name).map(|p| p.1)
}

// Called only for members of INFIX. The operators with a neutral element
// also accept zero or one argument in imported Content MathML.
pub(super) fn infix_arity(name: &str, arity: usize) -> bool {
    match name {
        "plus" | "times" | "and" | "or" | "union" | "intersect" => true,
        "minus" => matches!(arity, 1 | 2),
        "subset" | "prsubset" | "eq" | "lt" | "gt" | "geq" | "leq" => arity >= 2,
        _ => arity == 2,
    }
}

pub(super) fn resolve<'a, 'b>(n: Xml<'a, 'b>) -> Option<&'a str> {
    let s = tag(n);
    if s != "csymbol" {
        return known(s).then_some(s);
    }
    let name = n.text()?.trim();
    if n.children().any(|v| v.is_element()) {
        return None;
    }
    let cd = n.attribute("cd")?;
    if let Some(base) = n.ancestors().find_map(|x| x.attribute("cdbase"))
        && !matches!(
            base.trim_end_matches('/'),
            "http://www.openmath.org/cd"
                | "https://www.openmath.org/cd"
                | "http://www.w3.org/Math/MathML/cd"
        )
    {
        return None;
    }
    named(cd, name)
}

pub(super) fn named<'a>(cd: &str, name: &'a str) -> Option<&'a str> {
    let mapped = match (cd, name) {
        ("arith1", "unary_minus") => "negate",
        (
            "arith1",
            "times" | "plus" | "minus" | "divide" | "power" | "sum" | "product" | "root" | "abs"
            | "gcd" | "lcm",
        ) => name,
        ("arith2", "times") => "times",
        ("integer1", "factorial" | "quotient" | "remainder" | "factorof") => {
            if name == "remainder" { "rem" } else { name }
        }
        ("integer2", "divides") => "factorof",
        ("combinat1", "binomial") => "binomial",
        ("nums1", "i") => "imaginaryi",
        ("nums1", "e") => "exponentiale",
        ("nums1", "gamma") => "eulergamma",
        ("nums1", "NaN") => "notanumber",
        ("nums1", "pi" | "infinity" | "rational" | "based_integer" | "based_float") => name,
        ("bigfloat1", "bigfloat") => "bigfloat",
        (
            "complex1",
            "complex_cartesian" | "complex_polar" | "conjugate" | "argument" | "real" | "imaginary",
        ) => {
            if name == "argument" {
                "arg"
            } else {
                name
            }
        }
        ("rounding1", "floor" | "ceiling" | "trunc" | "round") => name,
        (
            "transc1",
            "sin" | "cos" | "tan" | "sec" | "csc" | "cot" | "sinh" | "cosh" | "tanh" | "sech"
            | "csch" | "coth" | "arcsin" | "arccos" | "arctan" | "arccot" | "arccsc" | "arcsec"
            | "arcsinh" | "arccosh" | "arctanh" | "arccoth" | "arccsch" | "arcsech" | "exp" | "ln"
            | "log",
        ) => name,
        ("minmax1", "min" | "max") => name,
        ("logic1", "true" | "false" | "and" | "or" | "xor" | "not" | "implies" | "equivalent") => {
            name
        }
        ("relation1" | "reln1", "eq" | "neq" | "lt" | "gt" | "geq" | "leq" | "approx") => name,
        ("relation1", "approximate") => "approx",
        ("quant1", "forall" | "exists") => name,
        (
            "fns1",
            "lambda" | "domain" | "inverse" | "identity" | "image" | "left_compose" | "codomain"
            | "range" | "compose" | "apply" | "restriction",
        ) => match name {
            "identity" => "ident",
            "left_compose" => "compose",
            "range" => "codomain",
            _ => name,
        },
        ("fns2", "kernel" | "image" | "right_compose") => name,
        ("fns1", "domainofapplication") => "domain",
        ("fns2", "apply_to_list") => "applyToList",
        ("fns2", "predicate_on_list") => "predicateOnList",
        ("setname1", "Z") => "integers",
        ("setname1", "R") => "reals",
        ("setname1", "N") => "naturalnumbers",
        ("setname1", "P") => "primes",
        ("setname1", "C") => "complexes",
        ("setname1", "Q") => "rationals",
        (
            "set1" | "multiset1",
            "set" | "multiset" | "emptyset" | "union" | "intersect" | "in" | "notin" | "subset"
            | "prsubset" | "notsubset" | "notprsubset" | "setdiff" | "cartesian_product" | "size"
            | "map" | "suchthat",
        ) => match name {
            "size" => "card",
            "cartesian_product" => "cartesianproduct",
            _ => name,
        },
        ("set1" | "multiset1", "cartesianproduct") => "cartesianproduct",
        ("interval1", "interval") => "interval_cc",
        (
            "interval1",
            "interval_cc" | "interval_co" | "interval_oc" | "interval_oo" | "integer_interval"
            | "oriented_interval",
        ) => name,
        ("list1", "map") => "listMap",
        ("list1", "suchthat") => "listSuchThat",
        ("list1", "list" | "selector" | "cons" | "first" | "rest") => name,
        ("list2", "cons" | "first" | "rest" | "append" | "reverse" | "nil" | "in") => name,
        ("list2", "list_selector") => "vector_selector",
        ("list2", "size") | ("list3", "length") => "card",
        (
            "calculus1",
            "int" | "defint" | "diff" | "partialdiff" | "nthdiff" | "partialdiffdegree",
        ) => name,
        ("limit1", "limit" | "above" | "below" | "both_sides" | "null") => name,
        ("numera", "tendsto") => "tendsto",
        ("veccalc1", "divergence" | "grad" | "curl" | "laplacian") => name,
        ("veccalc1", "Laplacian") => "laplacian",
        ("linalg3", "matrixcolumn") => "matrixcolumn",
        (
            "linalg1" | "linalg2" | "linalg3",
            "matrix" | "matrixrow" | "vector" | "determinant" | "transpose" | "vectorproduct"
            | "scalarproduct" | "outerproduct" | "vector_selector" | "matrix_selector"
            | "outer_product" | "vector_product" | "scalar_product",
        ) => match name {
            "scalar_product" => "scalarproduct",
            "vector_product" => "vectorproduct",
            "outer_product" => "outerproduct",
            _ => name,
        },
        (
            "s_data1" | "s_dist1" | "stats1",
            "mean" | "sdev" | "variance" | "median" | "mode" | "moment" | "momentabout",
        ) => name,
        ("piece1", "piecewise" | "piece" | "otherwise") => name,
        (
            "numera",
            "contourIntegral" | "surfaceIntegral" | "volumeIntegral" | "symbol" | "unary"
            | "binary" | "postfix" | "derivative" | "large" | "quantifier" | "percent" | "ratio"
            | "doubleFactorial" | "trace" | "norm" | "vec" | "call" | "intervalList" | "subscript"
            | "positive",
        ) => name,
        _ => return None,
    };
    Some(mapped)
}
