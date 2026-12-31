# Computing with formulas · rules 1.7.0

Select `kind=expression` and `form=evaluate`. The desktop, Rust library, CLI and HTTP service use the same offline evaluator. A request can start with LaTeX, Unicode, Presentation or Content MathML or a [controlled reading](math-v1.md) in Russian, US English or Simplified Chinese. Use `direction=parse` for spoken input. The [example file](../examples/queries.jsonl) is ready for `numera batch`.

## Reading the answer

| Field | Meaning |
| --- | --- |
| `source`, `ast`, `notation` | Original input, parsed source tree, and the formula as LaTeX, Presentation MathML, Content MathML and Unicode |
| `value` | Answer string. Exact fractions are reduced. Vectors, matrices, solutions and sets preserve their structure |
| `text` | Display answer. Numerical approximations carry the prefix ≈ |
| `evaluation.ast`, `evaluation.notation` | A second tree and the four corresponding representations of the computed answer |
| `evaluation.words` | A sentence in the requested language. Simple proper fractions use short readings such as “One third.” when unambiguous |
| `evaluation.approximate` | Whether evaluation used an approximate numeric result |
| `rules` | Includes `math.evaluate` and, where applicable, `math.rational`, `math.symbolic`, `math.approximate` or `math.spoken` |

The answer presentation is optional. Overlarge results can have a plain value without a second tree. A number beyond the language's scale vocabulary can have markup without a reading. The rounded decimal in the markup has the same precision as the displayed approximation. Preserve the approximation flag when exporting it.

## Definitions and variables

Use the **Context** controls in the desktop app or send string fields in the request's `context`. The expression evaluator accepts the following keys.

- `macros` supplies [LaTeX definitions](notation-v1.md#user-defined-latex-commands) used when parsing the expression and LaTeX bindings.

- `bindings` contains definitions separated by semicolons. Examples include `x=2;y=3`, `α₁=5`, `f(t)=t^3`, `f(x,y)=x^2*y`, `F=⟨-y,x⟩` and `A=[1,2;3,4]`. The evaluator parses the right-hand sides as mathematical input. It rejects duplicate definitions, unsupported names and recursive calls. Definitions are local to the request.
- For two vectors `a` and `b`, use `a·b` or `a*b` for a dot product and `a×b` for a three-dimensional cross product. In composite products, mark vector variables explicitly with `\vec{a}`. For two scalar values the three multiplication signs give the same answer.
- `variables` sets coordinate or solution order, for example `x,y,z`. For gradients, a function's formal parameters or the expression's free names determine the default order. Vector fields use Cartesian coordinates by default.

The variable of integration, summation, quantification or differentiation has local scope. In a derivative the evaluator first differentiates, then inserts any supplied evaluation point. For example, `f′(2)` with `f(t)=t^3` returns `12`. Without a definition of `f`, the expression still has notation and a reading in the corresponding modes.

```sh
numera render '∫₀¹ x² dx' -k expression -f evaluate --plain
numera render 'f′(2)' -k expression -f evaluate --set 'bindings=f(t)=t^3' --plain
numera render '∇{x²+y²}' -k expression -f evaluate --set 'variables=y,x' --plain
numera parse '积分下限零上限一被积函数艾克斯的二次方对艾克斯积分结束' -k expression -l zh-CN -f evaluate --plain
```

## Calculation coverage

| Operation | Input | Answer |
| --- | --- | --- |
| Exact fraction | `\frac{1}{2}+\frac{1}{3}` | `5/6` |
| Negative power and odd root | `2^(-3)`, `\sqrt[3]{-27}` | `1/8`, `-3` |
| Functions | `log₂(8)`, `sin(π/2)` | `3`, `1` |
| Factorials and binomials | `6!!`, `\binom{10}{4}` | `48`, `210` |
| Ordinary derivative | `d/dx (x³+2x)` | `3*x^2+2` |
| Mixed partial | `∂²/∂x∂y{x²*y³}` | `6*x*y^2` |
| Antiderivative | `∫ 2*x*cos(x²) dx` | `sin(x^2)+C` |
| Rational integrand | `\int \frac{x\,dx}{1+x^2}` | `ln(abs(1+x^2))/2+C` |
| Removable singularity | `∫₀¹ sin(x)/x dx` | `≈ 0.946083070367` |
| Trigonometric power | `∫ sin²(x) dx` | `x/2-sin(2*x)/4+C` |
| Definite integral | `∫₀¹ x² dx` | `1/3` |
| Symbolic endpoints | `∫ₐᵇ x² dx` | `b^3/3-a^3/3` |
| Nested integral | `\int_0^2\int_0^x y\,dy\,dx` | `4/3` |
| Area and volume | `∬₀¹ xy dA`, `∭₀¹ xyz dV` | `1/4`, `1/8` |
| Gaussian integral | `\int_{-\infty}^{\infty}\exp(-x^2)\,dx` | `≈ 1.772453850906` |
| Limit | `lim_{x→0} sin(x)/x` | `1` |
| One-sided limit | `lim_{x→0⁻} 1/x` | `-∞` |
| Indexed sum and product | `∑ᵢ₌₁ⁿ{i²}`, `∏ₖ₌₁⁵{k}` | `n*(n+1)*(2*n+1)/6`, `120` |
| Infinite product | `∏_{n=2}^∞(1-1/n²)` | `1/2` |
| Geometric series | `\sum_{k=0}^\infty 1/2^k` | `2` |
| Set operations | `{1,2}∪{2,3}`, `{1,2}∩{2,3}` | `{1, 2, 3}`, `{2}` |
| Logic | `∀x∈ℝ:x²≥0`, `∃x∈{1,2}:x>3` | `true`, `false` |
| Integer and rational roots | `∃!x∈ℕ:x²=4`, `∃x∈ℚ:x²=2` | `true`, `false` |
| Intervals and sets | `2∈(1,3)`, `[1,4]∩[2,5]`, `ℕ∩{0,1,2}` | `true`, `[2, 4]`, `{1, 2}` |
| Dot and cross products | `⟨1,2,3⟩·⟨4,5,6⟩`, `⟨1,2,3⟩×⟨4,5,6⟩` | `32`, `⟨-3, 6, -3⟩` |
| Parallel and perpendicular | `⟨1,2⟩∥⟨2,4⟩`, `⟨1,2⟩⊥⟨2,-1⟩` | `true`, `true` |
| Gradient and Laplacian | `∇{x²+y²}`, `∇²{x²+y²}` | `⟨2*x, 2*y⟩`, `4` |
| Divergence and curl | `∇·⟨x,y,z⟩`, `∇×⟨-y,x,0⟩` | `3`, `⟨0, 0, 2⟩` |
| Determinant | `det([1,2;3,4])` | `-2` |
| Linear system | `{x+y=3;x-y=1}` | `x=2, y=1` |

## Content MathML calculations

The [interactive examples](examples.html) use the same evaluator. For instance, `<apply><gcd/><cn>42</cn><cn>30</cn></apply>` returns `6`, and `<cn type="rational">1<sep/>3</cn>` gives an exact fraction. Strict Content can express `2+3` as `<apply><csymbol cd="arith1">plus</csymbol><cn>2</cn><cn>3</cn></apply>`.

Additional operations cover integer arithmetic and divisibility, trigonometric and hyperbolic functions, complex components, finite lists and sets, order statistics, population variance and moments, functions, lambdas and bounded comprehensions. [Examples with expected answers](../tests/fixtures/content.tsv) distinguish computational cases from those used for structure and reading. A custom `csymbol` never downloads a dictionary or executes code. An unknown operation needs a definition before it can produce a value.

## Assumptions and limits

- Exact arithmetic uses rational numbers with at most 4096 bits per component. Exact integer powers have magnitude at most 32. Angles are in radians, `log` uses base ten and `ln` uses base e. `0^0`, division by zero, negative factorials and functions outside their real domains report errors. Paired ± and ∓ signs generate two consistent branches.
- Symbolic differentiation covers elementary arithmetic, roots, powers, trigonometric, inverse trigonometric, hyperbolic, exponential and logarithmic functions. Antiderivatives include polynomials and selected elementary substitutions and products. A displayed `+C` represents an integration constant.
- Write the differentials in integration order, innermost first. Common limits apply to all axes of a multiple integral. To specify a box, use `\iint_{[0,2]\times[0,3]} 1\,dx\,dy` or a region name such as `D` with `bindings=D=[0,2]×[0,3]`. For `dA` and `dV`, the default coordinates are x,y and x,y,z. Finite box integrals can use tensor-product Gauss–Legendre quadrature. One-dimensional quadrature uses adaptive Simpson subdivision and changes of variables for infinite endpoints.
- For a contour, `\oint_{|z|=1}\frac{1}{z}\,dz` traverses the circle counterclockwise and returns approximately `6.28318530718i`. For a parameterized closed curve, use `\oint_C \vec{F}\cdot d\vec{r}` and `bindings=C(t)=⟨cos(t),sin(t)⟩;F=⟨-y,x⟩`. The parameter runs from zero to 2π. Both endpoints must agree. General surfaces, arbitrary regions and unrelated path parameter intervals require additional methods.
- Limits use substitution, leading polynomial terms and selected derivative rules for indeterminate forms. Infinite sums cover geometric series with ratio of magnitude less than one, exponential series from index zero or one, telescoping reciprocal products and certain even inverse powers. For integer `m≥2` the infinite product `∏_{n=m}^∞(1−1/n²)` is `(m−1)/m`. Symbolic finite sums cover low-degree polynomials starting at zero or one. Numerical error estimates do not certify convergence for arbitrary singular or oscillatory functions.
- Set operations support finite sets, overlapping closed intervals and selected number domains. Membership in `(a,b)` uses strict inequalities. ℕ starts at one. Quantifiers iterate over finite sets. For ℕ, ℤ, ℚ and ℝ, an algebraic procedure handles comparisons of polynomials through degree two with rational coefficients. Unions of disjoint intervals and general quantified formulas are outside this subset. Matrix indices start at one. Gaussian elimination handles square inverses, determinants and linear systems with a unique solution. Two-column cases select the first true condition.
- The [shared limits](catalog-v1.md) include a cooperative time budget, a bound on steps and checks on generated values. Unsupported operations, insufficient data and unestablished limits return `unsupported`. Invalid mathematical values return `undefined`. Oversized requests or computations return `limit_exceeded`. A successful reading or conversion alone does not establish that a calculation exists.
