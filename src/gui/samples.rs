//! The desktop gallery and the offline guide use the same validated examples.
use crate::{Syntax, UiLanguage};

pub(super) struct Sample {
    pub source: &'static str,
    pub bindings: &'static str,
    pub title: fn(UiLanguage) -> &'static str,
}

impl Sample {
    pub fn syntax(&self) -> Syntax {
        if self.source.starts_with('<') {
            Syntax::ContentMathml
        } else if self.source.starts_with('\\') {
            Syntax::Latex
        } else {
            Syntax::Unicode
        }
    }
}
const fn example(
    source: &'static str,
    bindings: &'static str,
    title: fn(UiLanguage) -> &'static str,
) -> Sample {
    Sample {
        source,
        bindings,
        title,
    }
}

pub(super) const SAMPLES: &[Sample] = &[
    example("∫₀¹ x² dx", "", UiLanguage::gallery_integral),
    example("∬₀¹ x*y dx dy", "", UiLanguage::gallery_double),
    example("∭₀¹ x*y*z dx dy dz", "", UiLanguage::gallery_triple),
    example("∮_{|z|=1} 1⁄z dz", "", UiLanguage::gallery_contour),
    example("d/dx (x³+2x)", "", UiLanguage::gallery_derivative),
    example("∂²/∂x∂y{x²*y³}", "", UiLanguage::gallery_partial),
    example("lim_{x→0} sin(x)⁄x", "", UiLanguage::gallery_limit),
    example("∑ₖ₌₁¹⁰ k²", "", UiLanguage::gallery_sum),
    example("∏ₖ₌₁⁵ k", "", UiLanguage::gallery_product),
    example("binom(10;4)+3!", "", UiLanguage::gallery_binomial),
    example("f′(2)", "f(t)=t^3", UiLanguage::gallery_prime),
    example("log₂(8)+√(16)", "", UiLanguage::gallery_log),
    example("vmatrix(1,2;3,4)", "", UiLanguage::gallery_det),
    example("{x+y=3;x−y=1}", "", UiLanguage::gallery_system),
    example("⟨1,2,3⟩×⟨4,5,6⟩", "", UiLanguage::gallery_cross),
    example("∇{(x²+y²+z²)}", "", UiLanguage::gallery_grad),
    example("⟨1,2⟩·⟨3,4⟩", "", UiLanguage::gallery_dot),
    example("∇×⟨−y,x,0⟩", "", UiLanguage::gallery_curl),
    example("∀x∈ℝ:x²≥0", "", UiLanguage::gallery_all),
    example("∃!x∈ℕ:x²=4", "", UiLanguage::gallery_exists),
    example("{1,2}∪{2,3}", "", UiLanguage::gallery_union),
    example("[1,4]∩[2,5]", "", UiLanguage::gallery_intersect),
    example("3∈{1,2,3}", "", UiLanguage::gallery_contains),
    example("{1,2}⊆{1,2,3}", "", UiLanguage::gallery_subset),
    example(
        "\\newcommand{\\sq}[1]{{#1}^{2}}\\sq{3+4}",
        "",
        UiLanguage::gallery_macro,
    ),
    example(
        "\\newcommand{\\pow}[2][3]{#2^{#1}}\\pow{2}+\\pow[4]{2}",
        "",
        UiLanguage::gallery_optional,
    ),
    example(
        "\\newcommand{\\dd}{\\,\\mathrm{d}}\\int_0^1\\frac{1}{1+x^2}\\dd x",
        "",
        UiLanguage::gallery_cmd,
    ),
    example(
        "<math><apply><root/><degree><cn>3</cn></degree><cn>27</cn></apply></math>",
        "",
        UiLanguage::gallery_content,
    ),
    example(
        "<math><apply><csymbol cd=\"arith1\">plus</csymbol><cn type=\"integer\">2</cn><cn type=\"integer\">3</cn></apply></math>",
        "",
        UiLanguage::gallery_strict,
    ),
    example(
        "<math><apply><plus/><cn type=\"rational\">1<sep/>2</cn><cn type=\"rational\">1<sep/>3</cn></apply></math>",
        "",
        UiLanguage::gallery_rational,
    ),
];
