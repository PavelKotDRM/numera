# Formulas and identifiers · rules 1.8.1

LaTeX, Unicode, Presentation MathML, Content MathML and controlled readings in three languages share a typed expression tree. This dictionary covers the mathematical notation accepted by Numera. [Notation](notation-v1.md) explains interchange and [Evaluation](evaluation.md) describes the supported calculations and their domains. The [macro expander](notation-v1.md#user-defined-latex-commands) handles declarations locally. File access and external commands are disabled. The [example gallery](examples.html) uses the same formula trees as the desktop app.

## Syntax and readings

From lowest to highest, the grammar binds implications, logical disjunction and conjunction, comparisons, set union and intersection, addition, multiplication, unary signs, powers, and postfix operators. Comparison chains test adjacent pairs. Powers associate to the right, so `-2^2` evaluates to −4. Visible parentheses survive conversion. Braces delimit operator arguments. Use paired `\left(` and `\right)` for scaled parentheses.

| Text | Additional LaTeX | ru-RU | en-US | zh-CN |
| --- | --- | --- | --- | --- |
| =, !=, ≠, ≈ | `\ne \neq \approx` | равно, не равно, приблизительно равно | equals, does not equal, approximately equals | 等于, 不等于, 约等于 |
| <, >, <=, >=, ≤, ≥ | `\le \leq \ge \geq` | меньше, больше, меньше или равно, больше или равно | is less than, is greater than, is less than or equal to, is greater than or equal to | 小于, 大于, 小于等于, 大于等于 |
| +, -, − | | плюс, минус | plus, minus | 加, 减 (unary 正, 负) |
| *, ×, ·, /, ÷ | `\times \cdot \div` | умножить на, разделить на | times, divided by | 乘以, 除以 |
| ^, integer superscript (x², 10⁻³) | `^{…}` | в степени | to the power of | 的…次方 |
| x², x³ | `x^2`, `x^3` | в квадрате, в кубе | squared, cubed | 的平方, 的立方 |
| ( ) | `\left( \right)` | открывается скобка, закрывается скобка | open parenthesis, close parenthesis | 左括号, 右括号 |
| sqrt(x), √(x) | `\sqrt{x}` | квадратный корень из | square root of | 平方根 |
| root(n,x) | `\sqrt[n]{x}` | корень степени n из x | root of degree n of x | x 的 n 次方根 |
| ∛x | `\sqrt[3]{x}` | кубический корень из икс | cube root of ex | 艾克斯的三次方根 |
| Stacked fraction | `\frac{a}{b}`, `\dfrac{a}{b}`, `\tfrac{a}{b}` | дробь, числитель …, знаменатель …, конец дроби | fraction … over …, end fraction | 分数 b 分之 a，分数结束 |
| sin, cos, tan | `\sin \cos \tan` | синус, косинус, тангенс | sine, cosine, tangent | 正弦, 余弦, 正切 |
| log, ln, abs | `\log \ln \abs` | логарифм, натуральный логарифм, модуль | logarithm, natural logarithm, absolute value | 对数, 自然对数, 绝对值 |
| ∫, ∬, ∭, ∮ | `\int \iint \iiint \oint` | интеграл, двойной, тройной, контурный интеграл | integral, double, triple, contour integral | 积分, 二重积分, 三重积分, 围道积分 |
| d/dx, ∂/∂x | `\frac{d}{dx}`, `\frac{\partial}{\partial x}` | производная, частная производная | derivative, partial derivative | 导数, 偏导数 |
| ′, ″ | `'`, `''`, `^{\prime}` | штрих, два штриха | prime, double prime | 一撇, 两撇 |
| lim, →, ∞ | `\lim \to \infty` | предел, стремится к, бесконечность | limit, tends to, infinity | 极限, 趋于, 无穷大 |
| ∑, ∏ | `\sum \prod` | сумма, произведение | sum, product | 求和, 连乘 |
| ∈, ∉ | `\in \notin` | принадлежит, не принадлежит | belongs to, does not belong to | 属于, 不属于 |
| ∀, ∃ | `\forall \exists` | для любого, существует | for all, there exists | 对任意, 存在 |
| ∪, ∩ | `\cup \cap` | объединение, пересечение | union, intersection | 并, 交 |
| ∇, ∇·, ∇×, ∇² | `\nabla`, with `\cdot`, `\times`, `^2` | градиент, дивергенция, ротор, лапласиан | gradient, divergence, curl, Laplacian | 梯度, 散度, 旋度, 拉普拉斯算子 |
| !, !! | `!`, `!!` | факториал, двойной факториал | factorial, double factorial | 阶乘, 双阶乘 |
| binom(n;k) | `\binom{n}{k}` | биномиальный коэффициент | binomial coefficient | 二项式系数 |
| x₂ | `x_2`, `x_{2}` | Икс с индексом два. | Ex subscript two. | 艾克斯下标二。 |
| xᵢ₊₁ | `x_{i+1}` | со сложным индексом … конец индекса | with subscript expression … end subscript | 下标表达式 … 下标结束 |
| v⃗ | `\vec{v}` | вектор | vector | 向量 |

## Reading and recovering formulas

Select `form=words` to get the written reading of a tree. The reader marks the end of compound operations. The inverse parser uses these phrases to recover the scope of fractions, roots, scripts, derivatives, limits, integrals, quantifiers, vectors and table rows. Chinese uses adjoining phrases without spaces. Use `direction=parse` with `syntax=latex`, `mathml`, `content_mathml` or `unicode` to recover notation. Use `form=evaluate` to calculate directly from the reading. The supported grammar is the controlled reading from this engine. Free dictation may require rewording.

Formula readings and `evaluation.words` use sentence case in Russian and English. Pauses and the final full stop are optional on input. Chinese uses `，` and `。`. The parser also accepts the earlier unpunctuated readings. Quoted data and literal identifiers retain their case.

In `mode=source`, a Russian formula may mix decimal points and commas. “Одна целая двадцать сотых” recovers `1,20`, while “один точка два ноль” recovers `1.20`. Earlier readings with unnamed separators cannot distinguish the two spellings. A named fractional scale now implies a comma for Russian formulas. Explicit separator words take precedence. Value mode continues to normalize numbers.

The reader counts adjacent identical delimiters. For example, `((x+y))` starts with “Open two parentheses”. A parenthesized argument keeps its own pair. The reader distinguishes subtraction from a following negative sign, and `x+x+x` retains both additions. In a derivative the order supplies the multiplicity of a single variable. A mixed derivative describes consecutive runs in order, so “twice with respect to ex, with respect to why” means `x, x, y`. See the [round-trip tests](../tests/formula_reading.rs).

The following readings recover `∫₀¹ x² dx`. They also evaluate to `1/3` in the [spoken calculation tests](../tests/fixtures/spoken_eval.tsv).

| Language | Reading |
| --- | --- |
| ru-RU | Интеграл от нуля до единицы, подынтегральная функция икс в квадрате по икс, конец интеграла. |
| en-US | Integral from zero to one of ex squared with respect to ex, end integral. |
| zh-CN | 积分，下限为零，上限为一，被积函数为艾克斯的平方，积分变量为艾克斯，积分结束。 |

Simple function arguments, logarithms, closed intervals and derivative orders follow the word order of the selected language. For example, `log₂(8)` reads as “Log base two of eight.” or “以二为底，八的对数。”. Compound arguments retain explicit boundaries. Ordinal row headings identify the rows of a matrix. Older unnumbered row headings remain valid input.

Additional vocabulary includes `cot sec csc exp sinh cosh tanh arcsin arccos arctan det tr norm`, set inclusion, empty sets, set difference, number domains, logical operators and arrows. See the [complete term tables](../src/languages/math.rs) and [command aliases](../src/expression/symbols.rs).

Use explicit multiplication for maximum clarity. Numeric coefficients such as `2x`, adjacent groups such as `(x+1)(x-1)` and separate single-letter factors such as `x y` are accepted. A function name followed by parentheses denotes application. Concatenations of two or three Cartesian coordinates such as `xy` and `xyz` in calculus input denote products. Otherwise a run of Latin letters is a single identifier. Use a decimal point inside lists. In `root(3,27)` the comma always separates the degree from the radicand.

## Identifiers

In expressions, `x_2`, `x_{2}` and `x₂` have the same lookup key. The subscript attaches to the base in both `x_2^3` and `x^3_2`. Group an index with braces when it contains a calculation. The reading closes a compound index explicitly. The reverse reader also accepts earlier phrases such as “Ex subscript two, end subscript.” The `identifier` kind keeps a literal underscore.

Use a Latin letter followed by Latin letters, ASCII digits or `_`, or a single Greek letter. The dictionary covers all 24 upper- and lowercase Greek letters and the variants ϵ, ϑ, ϰ, ϖ, ϱ, ς and ϕ. For example, `\Gamma`, `\omega`, `\vartheta` and `\varphi` select Γ, ω, ϑ and ϕ. The expression grammar reserves `sqrt`, `root`, `sin`, `cos`, `tan`, `log`, `ln` and `abs` for functions. The `identifier` class reads them as names. Use `pronunciation=literal` to retain the literal spelling. Letter-by-letter readings mark uppercase with “заглавная”, “capital” or “大写” and underscores with “подчёркивание”, “underscore” or “下划线”. Multi-letter names have spaces between elements. A single letter uses its mathematical name. Digits are read individually.

| Set | ru-RU | en-US | zh-CN |
| --- | --- | --- | --- |
| a…m | а, бэ, цэ, дэ, е, эф, гэ, аш, и, джей, ка, эль, эм | ay, bee, cee, dee, ee, ef, gee, aitch, eye, jay, kay, el, em | 诶, 比, 西, 迪, 伊, 艾弗, 吉, 艾尺, 艾, 杰, 开, 艾勒, 艾姆 |
| n…z | эн, о, пэ, ку, эр, эс, тэ, у, вэ, дубль-вэ, икс, игрек, зет | en, oh, pee, cue, ar, ess, tee, you, vee, double-u, ex, why, zee | 恩, 欧, 皮, 丘, 阿尔, 艾丝, 提, 优, 维, 达不溜, 艾克斯, 歪, 贼德 |
| α β γ δ θ λ μ π σ φ ω | альфа, бета, гамма, дельта, тета, лямбда, мю, пи, сигма, фи, омега | alpha, beta, gamma, delta, theta, lambda, mu, pi, sigma, phi, omega | 阿尔法, 贝塔, 伽马, 德尔塔, 西塔, 兰姆达, 缪, 派, 西格玛, 斐, 欧米伽 |

These names and phrase boundaries define the project's written protocol. Other spoken variants exist. See entries M1–M5 in the [source register](sources-v1.md).
