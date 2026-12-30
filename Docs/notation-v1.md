# Mathematical notation · rules 1.1.0

Numera uses LaTeX and Presentation MathML as its primary mathematical representations. [MathML Core](https://www.w3.org/TR/mathml-core/) describes mathematical notation. The similarly named [MatML](https://www.nist.gov/publications/matml-xml-information-exchange-materials-property-data) is an XML vocabulary for materials properties. Spoken forms follow the [formula dictionary](math-v1.md).

## Selecting a representation

For `render` the optional `syntax` field chooses the input grammar. For `parse` it chooses the output recovered from words. Valid values are `latex`, `mathml` and `text`. By default an expression starting with `<` uses XML. Other expressions use the LaTeX parser, which also accepts the documented plain operators. Numeric classes retain their ordinary spelling and recognize explicit markup. Explicit `text` disables commands and XML. Parsing words without `syntax` returns canonical plain text.

During rendering, `form=latex` and `form=mathml` return the requested markup in `text` without reading or evaluating the input. Successful conversions of the ten classes below expose both `notation.latex` and `notation.mathml`. `source` carries the original input. `value` carries canonical text or the exact result of evaluation. For `form=evaluate`, the markup still represents the original formula tree.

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

## Supported grammar

- LaTeX accepts the [listed commands](math-v1.md), `\tfrac`, delimiters `$…$`, `$$…$$`, `\(…\)` and `\[…\]`, and spacing commands `\,`, `\:`, `\;`, `\!`, `\ `, `\quad` and `\qquad`. Both fraction arguments require braces. Use `\mathrm{a\_2}` for a long identifier and `\operatorname{abs}(x)` for absolute value. See the [amsmath guide](https://www.latex-project.org/help/documentation/amsldoc.pdf).
- MathML uses one `math` root in the `http://www.w3.org/1998/Math/MathML` namespace, with or without a prefix. A fully unqualified tree is also accepted for short pasted fragments. Supported nodes are `mn mi mo mrow mfrac msup msqrt mroot`. In `mroot` the radicand precedes the degree. `msqrt` groups all children. Use `mo` for parentheses, `&lt;` and `&gt;` for XML comparison signs and UTF-8 for all input. See [Presentation MathML](https://www.w3.org/TR/MathML3/chapter3.html).
- An optional `semantics` wrapper supplies one presentation child followed by zero or more text-only `annotation` elements with `encoding="application/x-tex"` or `encoding="text/x-tex"`. Only the visible child is read. Annotations are inert. Accepted presentation attributes are `display` on `math`, `mathvariant` on `mi`, and boolean `fence` or `stretchy` on `mo`. Export generates a new namespace-qualified `math` tree.
- Multiplication must be explicit. MathML also supports invisible multiplication U+2062 and known function application U+2061. Use parentheses or a grouped argument. The AST and spoken form distinguish slash division `a/b` from a stacked fraction `\frac{a}{b}`.
- Unknown elements, active attributes, DTDs, external entities, processing instructions, arbitrary macros and Content MathML are rejected. Conversion uses no files, network access, browser engine or TeX interpreter. See the [XML parser options](https://docs.rs/roxmltree/latest/roxmltree/struct.ParsingOptions.html).

## Limits

Plain and LaTeX expressions allow 2048 bytes. MathML allows 16,384 bytes, 1024 XML nodes and 64 element levels. After parsing, expressions allow 512 tokens, 256 AST nodes and depth 32. The [numeric limits](catalog-v1.md) also apply. Input limits apply on every import, including a re-import after expanding a compact expression into a longer representation.
