# Mathematical notation · rules 1.8.1

Numera reads and writes LaTeX, Presentation MathML, [Content MathML](https://www.w3.org/TR/MathML3/chapter4.html) and linear Unicode notation. Browse the [typeset examples](examples.html) to compare these representations. [MathML Core](https://www.w3.org/TR/mathml-core/) describes mathematical notation. The similarly named [MatML](https://www.nist.gov/publications/matml-xml-information-exchange-materials-property-data) is an XML vocabulary for materials properties. Spoken forms follow the [formula dictionary](math-v1.md).

## Selecting a representation

For `render`, `syntax` selects the input grammar. For `parse` it selects the representation recovered from words, except for direct evaluation. Choose `latex`, `mathml`, `content_mathml`, `unicode` or `text`. Automatic detection recognizes an XML root, TeX commands and Unicode mathematical text. Both `text` and `unicode` accept linear expressions without TeX commands or XML. Parsing words without `syntax` returns canonical text. The plain `value` string may omit visual details such as fraction bars. Use `notation` for interchange.

During rendering, `form=latex`, `form=mathml`, `form=content_mathml` and `form=unicode` select the representation returned in `text`. All ten classes below expose `notation.latex`, `notation.mathml`, `notation.content_mathml` and `notation.unicode` on successful conversion. `source` carries the original input. For `form=evaluate`, `value` contains the answer, `notation` describes the source formula and `evaluation.notation` describes the [computed result](evaluation.md) when it fits the output limits.

| Class | LaTeX | Example MathML content inside `math` |
| --- | --- | --- |
| integer | `-007` | `<mo>−</mo><mn>007</mn>` |
| decimal | `12.50` | `<mn>12.50</mn>` |
| fraction | `\frac{3}{4}` | `<mfrac><mn>3</mn><mn>4</mn></mfrac>` |
| mixed_fraction | `2\,\frac{1}{3}` | `<mn>2</mn><mfrac><mn>1</mn><mn>3</mn></mfrac>` |
| percent | `5\%` | `<mn>5</mn><mo>%</mo>` |
| ratio | `2:3` | `<mn>2</mn><mo>:</mo><mn>3</mn>` |
| power | `10^{-3}` | `<msup><mn>10</mn><mrow><mo>−</mo><mn>3</mn></mrow></msup>` |
| scientific | `1.20\times 10^{3}` | `<mn>1.20</mn><mo>×</mo><msup><mn>10</mn><mn>3</mn></msup>` |
| identifier | `\alpha` | `<mi>α</mi>` |
| expression | `\sqrt{x^{2}+1}` | `<msqrt><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><mn>1</mn></msqrt>` |

Each numeric class checks the spelling, sign and precision of its own literals. An expression cannot substitute for an already evaluated number. Dates, times, currencies, units, ordinals and codes retain their specialized formats.

## LaTeX and Unicode

TeX input accepts the [listed commands](math-v1.md), delimiters `$…$`, `$$…$$`, `\(…\)` and `\[…\]`, and spacing commands including `\,`, `\:`, `\;`, `\!`, `\quad` and `\qquad`. Use braces on both arguments of `\frac` and `\binom`. User commands expand into the same math grammar as the built-in commands.

| Structure | LaTeX input | Unicode or linear input |
| --- | --- | --- |
| Stacked fraction | `\frac{a}{b}` | `(a)⁄(b)` with U+2044 |
| Compact fraction | `\frac{1}{2}+\frac{1}{3}` | `½+⅓` |
| Cube and fourth roots | `\sqrt[3]{27}+\sqrt[4]{16}` | `∛27+∜16` |
| Mathematical letter styles | `x^{2}+y^{2}` | `𝑥²+𝑦²` |
| Slash division | `a/b` | `a/b` |
| Subscript and power | `x_{i+1}^{-2}` | `xᵢ₊₁⁻²` |
| Indexed logarithm | `\log_2(8)` | `log₂(8)` |
| Definite integral | `\int_0^1 x^2\,\mathrm{d}x` | `∫₀¹{x²} ⅆx` |
| Partial derivative | `\frac{\partial^2}{\partial x\partial y}{x^2 y}` | `∂²/∂x∂y{x²×y}` |
| Function derivative | `\frac{\partial f(x,y)}{\partial x}` | `∂f(x,y)/∂x` |
| Prime on a named function | `\sin^{\prime}(x)` | `sin′(x)` |
| Right-hand limit | `\lim_{x\to 0^+}\ln(x)` | `lim_{x→0⁺} ln(x)` |
| Sum and product | `\sum_{k=1}^n k^2`, `\prod_{k=1}^n k` | `∑ₖ₌₁ⁿ{k²}`, `∏ₖ₌₁ⁿ{k}` |
| Vector | `\vec{v}`, `\langle 1,2,3\rangle` | `v⃗`, `⟨1,2,3⟩` |
| Matrix | `\begin{bmatrix}1&2\\3&4\end{bmatrix}` | `[[1,2],[3,4]]` or `[1,2;3,4]` |
| System | `\begin{cases}x+y=3\\x-y=1\end{cases}` | `cases(x+y=3; x−y=1)` |
| Set membership | `2\in\{1,2,3\}` | `2∈{1,2,3}` |
| Quantifier | `\forall x\in\mathbb{R}:x^2\geq 0` | `∀x∈ℝ:x²≥0` |

For complex bounds and operands, use `_{…}`, `^{…}` and `{…}` even in Unicode. Literal sets use `\{…\}` in LaTeX. Unicode export uses `⦃…⦄` to distinguish sets from structural braces. In a Russian formula, use semicolons or a comma followed by a space between arguments. Use decimal points for portable data. Superscripts are right associative unless braces delimit the exponent. The parser rejects consecutive explicit superscripts.

Matrix environments include `matrix`, `pmatrix`, `bmatrix`, `Bmatrix`, `vmatrix`, `Vmatrix`, `cases` and `aligned`. The reader also accepts common `array` column specifications and `\left\{ … \right.`. The renderer preserves delimiter style, rows and cell order. Technical identifiers can use `\mathrm{ABC\_01}`. Use `\operatorname{abs}(x)` or vertical bars for absolute value.

In an expression, `x_2`, `x_{2}` and `\mathrm{x_2}` produce `x₂` in Unicode and plain output. The LaTeX export is `x_{2}`. A numeric suffix on a longer name also works, as in `CO_2`. The preview places the index under the baseline even when Unicode lacks the corresponding glyphs. In that case the Unicode output keeps a braced index. Write `x_{1{,}20}` for one decimal index in a Russian formula and `x_{1,20}` for a pair of integers.

Use `` `x_2` `` in plain or Unicode expressions, or `\mathrm{x\_2}` in LaTeX, for the single identifier whose spelling contains an underscore. A LaTeX `\boxed{...}` keeps the box in the preview and preserves the value used in calculations.

Mathematical alphanumeric glyphs for Latin and Greek letters and digits map to ordinary letters and digits. For instance, `𝑥` and `x` share one variable. Use `\vec{x}` or `x⃗` to keep the vector annotation, and `\mathbb{R}` or `ℝ` for the real numbers. Compact fractions such as `⅓` and `⅝` are accepted in expressions and in the fraction class. A mixed number such as `2½` becomes a grouped sum in an expression and keeps its whole and fractional parts in `mixed_fraction`.

Plain expression text uses `frac(a;b)` for a stacked fraction. In earlier versions `((a)/(b))` could be read back as grouped division. The slash `/` still denotes ordinary division and the separate numeric `fraction` kind is unchanged. For Russian decimal commas, use `frac(1,20;2.30)` and `root(1,20;3,5)`. The integer-degree spelling `root(3,27)` remains valid.

Use `x^{x_1}` for an exponent with its own subscript. A subscript on a longer identifier can use explicit braces, as in `foo_bar_{n+1}`. The LaTeX exporter uses `\mathord{…}` to let another script attach to the whole preceding expression without adding spoken parentheses.

The order of postfix operators matters. In `3!‼`, a factorial followed by a double factorial gives 48. In `3‼!`, a double factorial followed by a factorial gives 6. Write `(3!)!` to apply the single factorial twice and obtain 720.

Unicode output uses `(x)⁄(2)` for a single stacked fraction. Nested fractions use `frac(1;frac(2;x²))` to avoid extra parentheses consuming the parser's depth budget. Explicit sets, intervals and vectors in Presentation MathML also count once per collection.

## User-defined LaTeX commands

Place definitions before the formula, or put just the definitions in `context.macros` (the desktop **LaTeX macros** field). In the second case, the same definitions are available to LaTeX formulas in `context.bindings`. Include one backslash per command in the editor and CLI, two inside JSON strings. Commands are local to the request. The original source includes inline definitions, while formats derived from the tree contain the expanded formula.

```tex
\newcommand{\sq}[1]{(#1)^2}
\newcommand{\pow}[2][3]{(#2)^{#1}}
\sq{3+4}+\pow{2}+\pow[4]{2}
```

This gives $(3+4)^2+(2)^3+(2)^4=73$. Braces after a command delimit the argument. Use parentheses or explicit groups in its replacement text to preserve precedence.

- `\newcommand`, `\renewcommand`, `\providecommand` and `\DeclareRobustCommand` accept up to nine parameters and an optional first argument with a default. Arguments can be individual tokens or braced groups. Use `#1` to `#9` in the body and `##` for a nested definition. An unescaped `%` starts a comment.
- `\def`, `\gdef`, `\edef`, `\xdef` and `\let` support aliases, delimited arguments and groups. Global definitions last only within the request.
- `\DeclareMathOperator{\op}{square}` gives a name to an operator. To evaluate `\op(4)`, supply `bindings=square(x)=x^2`. `\DeclarePairedDelimiter`, `\DeclarePairedDelimiterX` and `\DeclarePairedDelimiterXPP` support, for instance, `\DeclarePairedDelimiter{\abs}{\lvert}{\rvert}\abs*{-3}`.
- `\newenvironment` and `\renewenvironment` wrap mathematical material. The `\NewDocumentCommand` and `\NewDocumentEnvironment` families accept argument specifications `m`, `o`, `O`, `s`, `t`, `r`, `R`, `d` and `D`. In document environments, a final `b` or `+b` supplies the enclosed material as an argument. Parameters are available in both opening and closing code. Use tests such as `\IfBooleanTF` and `\IfNoValueTF` to select branches. See the [executable examples](../tests/macros.rs).
- Command and environment names can contain letters from other alphabets. For example, `\newcommand{\квадрат}[1]{{#1}^2}\квадрат{7}` and `\newcommand{\平方}[1]{{#1}^2}\平方{7}` give $49$.
- Expansion is bounded and does not start a TeX engine. File and network access, package loading, shell commands and unrestricted TeX programming are unavailable. Unknown commands, mismatched arguments, recursion and invalid redefinitions produce diagnostics.

## MathML

For Presentation input use a single `math` root in the `http://www.w3.org/1998/Math/MathML` namespace, with or without a prefix. A fully unqualified tree is also accepted. Use UTF-8 characters or numeric XML references for operators. Encode less-than and greater-than as `&lt;` and `&gt;`. `form=mathml` creates a new namespace-qualified [Presentation MathML](https://www.w3.org/TR/MathML3/chapter3.html) tree.

Both dialects also accept the 2,125 semicolon-terminated [named character references](https://html.spec.whatwg.org/multipage/named-characters.html) in the [offline table](../src/expression/mathml/entities.tsv). Examples include `&alpha;`, `&pi;`, `&ApplyFunction;`, `&DifferentialD;` and `&InvisibleTimes;`. Numera converts them to numeric XML references before parsing. The original source is available in `source`. Comments and CDATA are left alone. A recognized character still needs to be valid for its mathematical role.

- Token and grouping elements include `mn mi mo mrow mfenced mstyle mspace`. Use `mo` for operators, including invisible multiplication U+2062 and function application U+2061. Structural rows delimit operands. Font attributes can identify upright differentials, bold vectors and double-struck number domains.
- Layout elements include `mfrac msqrt mroot msub msup msubsup munder mover munderover mtable mtr mtd`. In `mroot` the radicand precedes the degree. A zero-thickness `mfrac` represents a binomial coefficient. An arrow accent in `mover` represents a vector.
- In a `semantics` wrapper, a recognized Content branch can supply the expression. For Presentation with a text-only TeX annotation, the visible child supplies the expression.
- The parser rejects unrecognized elements, arbitrary attributes, foreign namespaces, DTDs, external entities and processing instructions. Inert formatting attributes are allowlisted. Import does not run code or contact the network.

### Semantic input and output

Select `syntax=content_mathml` to require a Content tree. Automatic detection and `syntax=mathml` accept both dialects. A single Content fragment such as `<apply><plus/><cn>2</cn><cn>3</cn></apply>` is allowed. Use `form=content_mathml` for semantic output. With `mode=source`, validated Content input retains its source representation and annotations inside a `math` document. Using `mode=value` or converting through another format constructs a new semantic tree. Whitespace, IDs, numeric spelling, custom annotations and aliases can change.

The [fixture set](../tests/fixtures/content.tsv) and [round-trip tests](../tests/content_mathml.rs) exercise 150 element names from the [Content MathML 3 grammar](https://www.w3.org/TR/MathML3/appendixa.html), including qualifiers, structural children and legacy `fn`, `reln` and `declare`. Some elements have meaning only within their parent.

- Tokens include `ci`, `cn` with bases 2–36, rational, scientific, complex, double and hexadecimal floating-point forms, `cs`, `cbytes` and `csymbol`. The parser accepts both named elements and [Strict Content](https://www.w3.org/TR/MathML3/chapter4.html#contm.strict) applications with dictionary symbols, `bind`, `bvar` and `lambda`.
- Supported structures include functions and composition, arithmetic, relations, logic, quantifiers, sets, lists, intervals, statistics, vector and matrix operations, calculus, piecewise values, limits and domains. The [dictionary](../src/expression/mathml/content/dictionary.rs) maps known symbols. A local `share` resolves a fragment identifier in the same document. Missing targets, cycles and external references fail.
- External dictionary symbols and data retain their identity without fetching a URL. An unknown symbol can be read and converted. Evaluation needs a supported operation or a local definition. Numera uses `cd="numera"` for operations with no direct counterpart and class markers for grouping and styles. See the [writer](../src/expression/mathml/content/write.rs) for export details.
- The importer validates the supported mathematical structure, with limits on sizes, depth, metadata and references. Validity under a complete XML schema alone does not guarantee a calculable expression.

Both representations below evaluate to `1/3`.

```xml
<math>
  <msubsup><mo>∫</mo><mn>0</mn><mn>1</mn></msubsup>
  <msup><mi>x</mi><mn>2</mn></msup><mo>ⅆ</mo><mi>x</mi>
</math>
```

```xml
<math>
  <apply><int/><bvar><ci>x</ci></bvar>
    <lowlimit><cn>0</cn></lowlimit><uplimit><cn>1</cn></uplimit>
    <apply><power/><ci>x</ci><cn>2</cn></apply>
  </apply>
</math>
```

When a function has the name of a built-in operator with a different number of arguments, export can use an ordinary `ci` application. For example, `floor(x)` uses `<floor/>` while `floor(x,y)` uses `<ci>floor</ci>`. An explicit `<floor/>` in input still requires exactly one argument.

### Content export profiles

Different input trees sometimes use the same Content operator. For instance, `x₂` and `selector(x;2)` both use `selector`. Numera marks the explicit call with `class="numera-call"`. Its operands remain ordinary MathML children, so editing the second operand changes the recovered index. The [named call fixture](../tests/fixtures/content_named_calls.tsv) covers 53 spellings in three languages and both profiles.

| Class on the exported element | What it preserves |
| --- | --- |
| `numera-call` | A named operation such as `transpose(x)`, `grad(x)` or `plus(a;b)` |
| `numera-operator` | An operator used as an object, as in `operator("grad")` |
| `numera-apply` | Explicit application, including an indexed or primed function such as `apply(f₂;x)` |
| `numera-builder` | A collection or restricted lambda written with an explicit constructor |
| `numera-default-degree`, `numera-default-about` | An omitted degree of 1 or origin of 0 supplied by the Strict writer for `moment` |

Keep the class attributes when exchanging files. Removing a marker leaves the ordinary Content interpretation. For example, an unmarked `selector` with one index imports as a subscript. Local names that do not fit the native argument list use `ci`. The reader derives the tree from the XML elements, dictionary and arguments. These markers carry no copy of the input formula.

In Russian source mode a decimal comma belongs to the individual number. A Presentation MathML number can contain `<mn>1,20</mn>` directly. Both Content profiles write `<cn type="real" class="numera-decimal-comma">1.20</cn>` so that readers expecting a decimal point still receive a valid number. Numera restores the comma from the class on import. Removing that class removes the spelling information.

Inside a list, `1{,}20` explicitly marks one decimal literal in LaTeX and linear Unicode notation. In a Russian formula `f(1,20;2,30)` has two decimal arguments and `f(1,2)` has two integer arguments. An ampersand explicitly separates columns inside a LaTeX matrix. The compact square matrix syntax `[1,2;3,4]` still uses commas as column separators.

The optional `context.content_profile` field applies to all ten mathematical classes. It selects the form of `notation.content_mathml` for the input formula, its computed answer and the formula recovered from a reading.

- `standard` is the default. It writes named Content elements and preserves the validated XML source for direct Content input in source mode.
- `strict` constructs a new tree from the expression, even in source mode. Operators become `csymbol` references. Variables and functions use `ci`, `bind` and `bvar`. A definite integral uses `calculus1.defint` with an oriented interval and a lambda. A derivative with an operand has explicit free arguments. The XML source remains available separately in `source`.

The [strict writer](../src/expression/mathml/content/write/strict.rs) uses [OpenMath dictionaries](https://openmath.org/cd/) for standard operators. Class markers preserve layout choices such as a stacked fraction, a determinant or the omitted index of a square root. Constructs outside those dictionaries use a symbolic application or a `numera` dictionary symbol. Other programs may require definitions for these symbols. This export does not retain XML comments, source annotations, IDs or sharing. Compare the two profiles in the [gallery](examples.html) or run [the strict export tests](../tests/strict_export.rs).

Common one-variable comprehensions use `map` and `suchthat` from `set1` or `list1`. Lists keep repeated elements. A restricted function uses `fns1.restriction`. For `fns1.range`, the reader recovers the codomain. For `fns1.image`, it recovers the image. Row-oriented `linalg2` and column-oriented `linalg3` matrices are stored in row order internally.

## Limits

Plain, Unicode and expanded LaTeX expressions allow 2048 bytes. `context.macros` allows 8192 UTF-8 bytes. Expansion allows 128 declarations, 1024 expansions, 16,384 intermediate tokens and depth 48. MathML allows 16,384 bytes, 1024 XML nodes and 64 element levels. After parsing, expressions allow 512 tokens, 256 AST nodes and depth 32. The [numeric limits](catalog-v1.md) also apply. Input limits apply on every import, including a re-import after expanding a compact expression into a longer representation.
