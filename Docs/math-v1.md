# Formulas and identifiers · rules 1.1.0

LaTeX, Presentation MathML and plain text feed the same typed syntax tree. Literals use the numeric readers. Multiplication must be explicit. The parser rejects unsupported commands, environments, proof instructions and symbols. It does not execute TeX, macros, HTML, external links or file operations. Parentheses are preserved. LaTeX braces group terms, with grouping spoken when needed.

## Syntax and readings

Precedence increases down the first five rows. Only one comparison is allowed per level. Ordinary arithmetic associates to the left. Exponentiation associates to the right and binds more tightly than a unary sign, so `-2^2` evaluates to −4. Plain function arguments require parentheses. LaTeX also accepts braces or paired `\left(` and `\right)`. The [notation guide](notation-v1.md) maps structural MathML elements to this grammar. The separate `ratio` and `fraction` classes have their own grammars.

| Text | Additional LaTeX | ru-RU | en-US | zh-CN |
| --- | --- | --- | --- | --- |
| =, !=, ≠, ≈ | `\ne \neq \approx` | равно, не равно, приблизительно равно | equals, does not equal, approximately equals | 等于, 不等于, 约等于 |
| <, >, <=, >=, ≤, ≥ | `\le \leq \ge \geq` | меньше, больше, меньше или равно, больше или равно | is less than, is greater than, is less than or equal to, is greater than or equal to | 小于, 大于, 小于等于, 大于等于 |
| +, -, − | | плюс, минус | plus, minus | 加, 减 (unary 正, 负) |
| *, ×, ·, /, ÷ | `\times \cdot \div` | умножить на, разделить на | times, divided by | 乘以, 除以 |
| ^, integer superscript (x², 10⁻³) | `^{…}` | в степени | to the power of | 的…次方 |
| ( ) | `\left( \right)` | открывается скобка, закрывается скобка | open parenthesis, close parenthesis | 左括号, 右括号 |
| sqrt(x), √(x) | `\sqrt{x}` | квадратный корень из | square root of | 平方根 |
| root(n,x) | `\sqrt[n]{x}` | корень степени n из x | root of degree n of x | x 的 n 次方根 |
| Stacked fraction | `\frac{a}{b}`, `\dfrac{a}{b}`, `\tfrac{a}{b}` | дробь … делённое на … конец дроби | fraction … over … end fraction | 分数 b 分之 a 分数结束 |
| sin, cos, tan | `\sin \cos \tan` | синус, косинус, тангенс | sine, cosine, tangent | 正弦, 余弦, 正切 |
| log, ln, abs | `\log \ln \abs` | логарифм, натуральный логарифм, модуль | logarithm, natural logarithm, absolute value | 对数, 自然对数, 绝对值 |

The Greek names listed below also work as LaTeX commands, including `\pi`. Compound arguments have audible boundaries. In `root(3,27)` the comma after the integer degree separates arguments even for ru-RU. Use a point for decimals in such calls. Scaled parentheses must be paired. A second superscript after an explicitly grouped exponent requires parentheses.

For `direction=parse, kind=expression` the reverse grammar accepts an unsigned integer or identifier, or two such atoms with one operator from `+ - * / = < >`. Complex expressions and spoken stacked fractions support only forward reading. Use `kind=fraction` to recover ordinary fractions from words.

`form=evaluate` returns the reduced rational or integer together with the AST. Allowed nodes are decimal or integer literals, parentheses, unary signs, `+ - * / ^` and stacked fractions. Exponents must be integers in 0–32. Division by zero and `0^0` are undefined. Variables, comparisons and functions are rejected in this mode. Reading and format conversion do not evaluate the formula.

## Identifiers

Use a Latin letter followed by Latin letters, ASCII digits or `_`, or one lowercase Greek letter from the table. The expression grammar reserves `sqrt`, `root`, `sin`, `cos`, `tan`, `log`, `ln` and `abs` for functions. The `identifier` class reads them as names. Use `pronunciation=literal` to retain the literal spelling. Letter-by-letter readings mark uppercase with “заглавная”, “capital” or “大写” and underscores with “подчёркивание”, “underscore” or “下划线”. Multi-letter names have spaces between elements. A single letter uses its mathematical name. Digits are read individually.

| Set | ru-RU | en-US | zh-CN |
| --- | --- | --- | --- |
| a…m | а, бэ, цэ, дэ, е, эф, гэ, аш, и, джей, ка, эль, эм | ay, bee, cee, dee, ee, ef, gee, aitch, eye, jay, kay, el, em | 诶, 比, 西, 迪, 伊, 艾弗, 吉, 艾尺, 艾, 杰, 开, 艾勒, 艾姆 |
| n…z | эн, о, пэ, ку, эр, эс, тэ, у, вэ, дубль-вэ, икс, игрек, зет | en, oh, pee, cue, ar, ess, tee, you, vee, double-u, ex, why, zee | 恩, 欧, 皮, 丘, 阿尔, 艾丝, 提, 优, 维, 达不溜, 艾克斯, 歪, 贼德 |
| α β γ δ θ λ μ π σ φ ω | альфа, бета, гамма, дельта, тета, лямбда, мю, пи, сигма, фи, омега | alpha, beta, gamma, delta, theta, lambda, mu, pi, sigma, phi, omega | 阿尔法, 贝塔, 伽马, 德尔塔, 西塔, 兰姆达, 缪, 派, 西格玛, 斐, 欧米伽 |

These names and phrase boundaries define the project's written protocol. Other spoken variants exist. See entries M1–M4 in the [source register](sources-v1.md).
