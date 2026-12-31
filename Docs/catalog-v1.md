# Numera working catalog 1.4

Revision of December 31, 2026 for rule set `1.8.1`. This catalog defines the scope for review. Approval and release are pending. See the [source register](sources-v1.md), [formula dictionary](math-v1.md) and [notation guide](notation-v1.md).

## Reading the matrix

Every row has separate tests for ru-RU, en-US and zh-CN. The arrow ↔ covers reading a representation and recovering a value from words. The arrow → covers rendering only. A question mark flags a possible need for additional context or a choice among candidates. “Same” means the preceding language column. Combinations outside this matrix are rejected.

**Each class marked with an asterisk also supports `latex →`, `mathml →`, `content_mathml →` and `unicode →` in all three languages.** The three language packs cover 311 combinations of locale, input class, form and direction. Use `syntax` to select the input grammar for rendering or the returned representation for parsing words. For these ten classes, the `notation` object carries all four representations. For these classes, `macros` accepts LaTeX definitions and `content_profile` selects `standard` or `strict` [Content MathML export](notation-v1.md#content-export-profiles). Plain `numeric` output is a machine-readable rendering. Parsing words defaults to canonical plain text and a structured result. The original source is available as `source`. Reverse conversion cannot recover every original separator, alias or space.

The [coverage tests](../tests/catalog.rs) check 241 forward and 70 reverse combinations and reject the other 877, including two ordinal forms for `integer`. Their reference data is in [golden.tsv](../tests/fixtures/golden.tsv), [notation.tsv](../tests/fixtures/notation.tsv) and [spoken_eval.tsv](../tests/fixtures/spoken_eval.tsv). Use `numera catalog` for the installed languages and allowed context fields. The [API contract](api-v1.md) describes the wire format.

| Class `kind` | ru-RU | en-US | zh-CN | Context and bounds | Basis |
| --- | --- | --- | --- | --- | --- |
| integer * | words ↔, digits ↔, numeric →, collective ↔ | words ↔, digits ↔, numeric → | words ↔, digits ↔, numeric → | Russian agreement ?. EN/ZH style. Russian collectives cover 2–10 | R1, L1, E1, Z1, M3, M4 |
| decimal * | words ↔, digits ↔, numeric → | same | same | Read the decimal part by digit or by place. See float options below | R2, L1, E1, Z1, M3, M4 |
| ordinal | words ↔ ?, mixed ↔ ?, numeric → | words ↔, mixed ↔, numeric → | same | RU 0–999999. Named scales for EN and ZH. RU agreement and style | R3, E1, Z1 |
| fraction * | words ↔, numeric → | same | same | Named numerator, denominator 2–999 | R2, E2, Z2, M3, M4 |
| mixed_fraction * | words ↔, numeric → | same | same | Named whole part, 0 < numerator < denominator | R2, E2, Z2, M3, M4 |
| percent * | words ↔, numeric → | same | same | Integer or decimal | L1, R2, E1, Z2, M3, M4 |
| ratio * | words ↔, numeric → | same | same | Two integers, right operand nonzero | M1, Z2, M3, M4 |
| power * | words ↔, numeric → | same | same | `10^k` with integer k from −9999 to 9999 | M1, M3, M4 |
| scientific * | words ↔, numeric → | same | same | Mantissa and exponent subject to the same bounds | L1, M1, M3, M4 |
| date | words ↔ ?, numeric → | same | same | `calendar=gregorian`, `date_order=dmy/mdy`, years 0001–9999 | D1, D4, Z3 |
| time | words ↔, numeric → | same | same | `clock=h12/h24`, `timezone` | D1, Z3, D2, D3 |
| currency | words ↔ ?, numeric → | same | same | `currency=RUB/USD/EUR/CNY`, at most two decimal places | L1, C1, C2, Z3 |
| unit | words ↔ ?, numeric → | same | same | Unit symbol, quantity with a symbol or a number with `context.unit` | U1–U4, L1, R2 |
| code | words ↔, digits ↔, numeric → | same | same | `purpose=code/phone`, telephone extensions | L1, Z1, P1–P3 |
| text | words → | same | same | Prose, abbreviations, angles, quantities, phone numbers, dates and times | U1–U5, D1–D4, P1–P4 |
| marking | words →, digits → | same | same | Model numbers, Greek letters and optional factory dictionaries | U1–U5 |
| identifier * | words ↔ | same | same | `pronunciation=letters/literal`, up to 32 characters | M1, M2, M3, M4 |
| expression * | words ↔, evaluate ↔ | same | same | `syntax=latex/mathml/content_mathml/unicode/text`, `pronunciation` for reading, `bindings` and `variables` for [evaluation](evaluation.md) | M1, M2, M3, M4, M5 |

`kind=integer, form=ordinal` is equivalent to `kind=ordinal, form=words`. With an integer, `form=mixed` follows the corresponding rules for ordinals. API identifiers are case-sensitive. Word input tolerates changes in case and repeated spaces, Russian `е` in place of `ё`, and a space in place of the English tens hyphen. Rendered words generally start in lowercase. English month names, abbreviations and explicit identifiers preserve capitals.

## Numbers

- The plain grammar accepts ASCII or fullwidth digits, a leading `+`, `-` or `−`, and surrounding whitespace. Decimals use a point, or a comma in Russian, with at least one digit on either side. Use groups of three in the integer part with U+0020, U+00A0 or U+202F, or commas in EN/ZH. Do not mix grouping styles. Fullwidth `＋`, `－`, `％`, the ideographic space, fraction slash `⁄` and ratio sign `∶` are normalized. Numbers in formulas have no grouping.
- A literal can contain up to 1024 digits including zeros. `numeric` and `digits` work beyond machine integer widths. Named scales run through decillion in RU and EN (triads, 36 significant integer digits) and 万亿 in ZH (groups of four, 16 digits). Exceeding the dictionary produces a limit error. Digit reading is available for large values. All decimal values stay exact.
- `mode=source` retains the sign, leading zeros and written precision. `mode=value` removes a leading plus, initial zeros, trailing fractional zeros and the sign of a zero value. Codes and marking fields keep every digit. Machine values use a point and no grouping. Russian `-0012,50` has two initial zeros and ends with “пятьдесят сотых”. English `12.50` gives “twelve point five zero”, Chinese “十二点五零”. Russian names tenths through billionths, then reads the separator and digits for longer decimals. `digits` spells out each digit and the separator.
- Finite `f32` and `f64` inputs support `shortest` for a round trip to the same floating-point type, or `fixed` for 0–18 places rounded to nearest, ties to even. Conversion to a binary float loses the original decimal spelling.
- `fraction` accepts `N/D` and `N⁄D`, while `mixed_fraction` accepts `W N/D`. A single sign applies to the whole. Readings of `3/4` include “три четвёртых”, “three quarters” and “四分之三”. Readings of `2 1/2` include “две целых одна вторая”, “two and one half” and “二又二分之一”. Reverse parsing also accepts “половина”, “четверть”, “a half”, “a quarter”, “fourth” and their supported inflections. If several numerator boundaries are possible, as in “one hundred twenty thirds”, a list of candidates is returned. Each mixed-fraction candidate must have a proper fractional part.
- `percent` takes `N%` or `N％`. `ratio` takes `A:B` or `A∶B`. Readings include “пять процентов”, “five percent”, “百分之五” and “два к трём”, “two to three”, “二比三”. Plain powers `10^-3` and `10⁻³` and scientific forms `1.20e-3`, `1.20E−3` and `1.20×10^-3` (also `*` or `·`) keep the exponent. Markers include “умножить на десять в степени”, “times ten to the power of” and “乘以十的…次方”.
- `ordinal` accepts a nonnegative integer or a supported alphanumeric ordinal. Specify Russian agreement with `gender=masculine/feminine/neuter`, `case=nominative/genitive/dative/accusative/instrumental/prepositional` and, as needed, `animacy=animate/inanimate` and `number=singular/plural`. Plural forms have no gender. Only the final part of a compound ordinal changes. Common forms include `4-й`, `4-го`, `4-му` and `4-я`. Nonstandard `4-ый` is recognized and can be requested with `style=legacy` for compatibility. Cardinals take no suffix. English examples include `11th`, `21st`, `22nd`, `23rd` and `24th`. Chinese uses `第4` and `第四`.
- Standalone cardinals use dictionary forms. In a Russian phrase, `noun` specifies a lemma. The built-in dictionary contains книга, стол, окно, кот and студент. For an unknown inflection the caller supplies the complete `noun_form`. Gender and animacy are checked against known nouns. Oblique cases affect components of the cardinal. Collectives are standalone forms from двое to десятеро. `profile=citation` selects nominative and supplies masculine singular where applicable, leaving the gender of an unknown noun unspecified. Explicit agreement needs a case.
- English `style=spaced` separates tens and units. Chinese `style=liang` selects 两 in supported positions before hundreds and larger scales. A standalone 2 before a measure takes 两, and ordinal 第 takes 二. Reverse parsing allows 二 and 两 to coexist before hundreds and thousands.

## Applied formats

- Dates accept `YYYY-MM-DD`, `DD.MM.YYYY`, `YYYY年M月D日`, `D/M/YYYY` or `M/D/YYYY`. When both field orders are valid and distinct the result includes both interpretations and their field order. `2024-02-29` reads as “двадцать девятое февраля две тысячи двадцать четвёртого года”, “February twenty-ninth, two thousand twenty-four” or “二零二四年二月二十九日”. The Gregorian calendar determines leap years and month lengths.
- Times accept one or two hour digits, two minute digits and optional seconds. Use `8:05`, `08:05:07`, `2:05 PM` or `2:05pm`. Periods in `a.m.` and `p.m.` are optional. A zone can be `Z`, `UTC` or `±HH:MM` through 14:00 inclusive. Offsets may have a UTC prefix. The output value uses 24 hours, preserves seconds and retains the offset. Missing zones mean local wall time. Named zones and zone conversion are outside scope.
- For `02:05`, default readings are “два часа пять минут”, “two oh five AM” and “两点零五分”. American English uses the 12-hour clock by default. A clock setting overrides automatic selection. With `clock=h24` the English readings for `02:05` and `14:00` are “zero two zero five” and “fourteen hundred”. Seconds are spoken when present, including zero. The parser also recognizes clock readings from version 0.6.
- With `clock=h12` or an explicit period, exact midnight and noon read as “полночь” and “полдень”, “midnight” and “noon”, or “午夜十二点整” and “中午十二点整”. Russian uses ночи at 00–04, утра at 05–11, дня at 12–17 and вечера at 18–23. Mandarin uses 午夜 at 00, 凌晨 at 01–05, 上午 at 06–11, 中午 at 12, 下午 at 13–17 and 晚上 at 18–23. These boundaries are reading preferences. Mandarin reverse input also accepts 半, 一刻 and 三刻.
- Currency accepts a code or symbol before or after a number, or a `currency` field. In this catalog `₽ $ € ¥` denote RUB, USD, EUR and CNY respectively. An amount without a designator requires an ISO code in context. Minor units are kopecks, cents, cents and fen. Chinese CNY uses 元, 角 and 分. `1.05 USD` reads as “один доллар пять центов”, “one dollar and five cents” or “一美元五美分”. A supplied fraction is padded to two digits in source mode (`1.2 USD` → `1.20 USD`). Excess precision is rejected.
- Amounts below one major unit can be read as kopecks, US cents, euro cents or fen. Standalone “five cents” and “пять центов” require a choice of USD or EUR. Chinese `0.05 CNY` gives “五分”, `2.05 CNY` gives “两元零五分” and `2.00 CNY` gives “两元整”. Source mode distinguishes `2.00` from `2` and keeps additional leading zeros.
- Supply a unit after the number or via `unit`. Symbols are case-sensitive. `m² m³ m/s²` also accept powers written using `^`. Russian integers agree with the noun, while fractions take genitive singular. English distinguishes singular and plural. Chinese units are invariant. Chinese `一千米` and `两千克` can have two number boundaries. Pass `unit` to select the intended one.

### Measurements and symbols

The [offline dictionary](units.html) lists 2,505 entries with all three readings and an example per language. The 14,384 input spellings include primary keys, aliases, names and explicit code forms for 545 entries of the Russian OKEI classifier and 52 international entries in its Annex A. The latter are separate from the main classifier. See the [Russian guide](units-ru.md) and [source register](sources-v1.md). These are counts of the shipped tables. Products, rates, multipliers and powers allow additional expressions.

- A lookup can use any installed language independently of the output. For example, `2 мА`, `2 mA` and `2 毫安` all read as “two milliamperes” with `locale=en-US`. Search is case-insensitive after an exact match. Conversion distinguishes `mA` from `MA` and `Mb/s` from `MB/s`.
- The dictionary expands the 24 decimal SI prefixes for eligible symbols, including gram for mass, and the 10 binary prefixes for data units. The micro sign, Greek mu and ASCII `u` are aliases in prefixed units. The parser accepts `m2`, `m^2`, `m²`, products such as `N·m`, `W/(m²·K)` and the equivalent `W m^-2 K^-1`. A power applies to its factor. Normalization preserves magnitude, so `2 km` stays `2 km`.
- Provide `context.unit` to select a conflicting abbreviation or recover an arbitrary composed unit from a reading. The returned `applied_context.unit` is a reusable canonical key. For example, `pc` defaults to parsec, while `context.unit="ОКЕИ:796"` selects pieces. For a quantity alone, use the code as `context.unit` or enter `2 ОКЕИ:796`. A bare code such as `796` remains a number. The [lookup API](api-v1.md#unit-lookup) distinguishes default aliases and spellings that need context.

A selection from the dictionary follows.

| Code | ru-RU (additional symbol) | en-US | zh-CN |
| --- | --- | --- | --- |
| m, km, cm, mm | метр (м), километр (км), сантиметр (см), миллиметр (мм) | meter, kilometer, centimeter, millimeter | 米, 千米, 厘米, 毫米 |
| kg, g, L | килограмм (кг), грамм (г), литр (л) | kilogram, gram, liter | 千克, 克, 升 |
| s, min, h | секунда (с), минута (мин), час (ч) | second, minute, hour | 秒, 分钟, 小时 |
| °C | градус Цельсия | degree Celsius | 摄氏度 |
| m², m³ | квадратный метр (м²), кубический метр (м³) | square meter, cubic meter | 平方米, 立方米 |
| km/h, m/s, m/s² | километр в час (км/ч), метр в секунду (м/с), метр в секунду в квадрате (м/с²) | kilometer per hour, meter per second, meter per second squared | 千米每小时, 米每秒, 米每二次方秒 |
| kg/m³ | килограмм на кубический метр (кг/м³) | kilogram per cubic meter | 千克每立方米 |

### Technical text and model codes

- `text` and `marking` retain the original in `source` and `value`. Both support technical prose, line breaks, Greek letters, measurements, dimensions and `α=30°`. Neither has a general inverse. Ordinary text leaves mixed words such as `ВП14-12М2` unchanged.
- Only `marking` splits letter and number fields. `form=words` reads groups, including a complete numeric marking such as `14-12`. `form=digits` spells out individual digits. [Custom dictionaries](dictionaries-ru.md) can provide explicit field expansions, exact readings and templates.
- In `marking`, `ВП14-12М2` reads as “ВП четырнадцать двенадцать М два”, “ВП fourteen twelve М two” or “ВП 十四 十二 М 二”. A field separator has no arithmetic meaning. English and Cyrillic letter runs keep their original spelling. `X007β12` retains both leading zeros. `Ω12` contains omega, while `12 Ω` measures resistance.
- Numeric codes accept an optional leading plus and spaces or hyphens between digit groups. They always read individual digits. Chinese accepts 〇 for zero. Mathematical identifiers retain their own grammar.
- For `purpose=phone`, parentheses around the area code, dashes, spaces and dots are supported. A leading plus and all digits are retained. The value drops formatting and separates an optional extension with `;ext=`. This is a pronunciation aid and does not check number assignment. In Russian, commas mark groups of one to three digits. A compact Russian national number beginning with 7 or 8 uses groups of 1, 3, 3, 2 and 2. `form=digits` reads each digit separately. US English reads zero and accepts oh. Chinese uses 加 for plus and 幺 for one, also accepting 一 and the earlier 正 prefix. See the [examples](phones-ru.md).
- Prose reads telephone fields following labels such as “тел.”, “phone” and “电话” or when the format indicates a phone number. English also recognizes `202-555-0100`, and Chinese recognizes `138 0013 8000` and `010-1234-5678` (P4). Unlabelled continuous integers and thousands groups remain ordinary numbers. Use the dedicated phone setting for ambiguous numbers.
- Prose reuses the date and clock readers for complete fields, including `2024-02-29`, `29.02.2024`, `2024年2月29日` and `14:30`. A named Russian date can use a neuter ordinal for the day or an inflected form in context (D4). Explicit scales and ratios such as “ratio 12:30” and `2∶3` use the ratio reader. A bare field with a colon can be ambiguous. Use `time`, `date` or `ratio` to specify the intended meaning and obtain diagnostics for invalid fields.
- [Identifiers and expressions](math-v1.md) have a bounded grammar. Free-form speech outside the grammar yields a typed error.

### Mode scope

Signs and zeros affect integer, decimal and digit readings. Mode applies to numeric components of ratios, percentages, scientific notation and measurements. A fraction has one sign and its denominator is read by magnitude. Ordinals, collectives and denominators do not encode field width. Codes always keep zeros. Calendar fields and monetary minor units use their own fixed widths. Reverse parsing returns canonical units, currencies, typographic signs and separators.

## Resource budget and acceptance

The initial `cargo run --release --example probe` measured 2000 Windows x64 iterations with Rust 1.101.0. Processing 1024 digits through BigInt and serializing 13,311 bytes took 21.6 µs median and 24.6 µs p99. The probe also exercised construction of an Axum route and an eframe frame. See the [verification report](acceptance.md) for measurements of the full engine. The target is p99 below 20 ms for typical conversions in a warm release process.

| Resource | Limit |
| --- | --- |
| UTF-8 input including MathML / plain, Unicode or LaTeX expression | 16,384 / 2048 bytes |
| XML nodes / element depth | 1024 / 64 |
| Digits / identifier length | 1024 / 32 characters |
| LaTeX definitions / expansions / intermediate tokens / nesting | 128 / 1024 / 16,384 / 48 |
| Context fields / key and value length | 16 / 128 bytes each, with up to 8192 bytes for the `macros` value |
| Formula tokens / AST nodes / AST and parser depth | 512 / 256 / 32 |
| Alternatives or candidates | 8 |
| Core time / HTTP timeout | 250 ms with cooperative checks / 5 s |
| Dictionary files | 2 MiB per library, up to 64 dictionaries and 4,096 entries in total. Inline arrays also fit within the request limit |
| Core working data | 8 MiB logical budget, including estimated token and string expansion. Excludes shared tables, code and process stack |
| HTTP body, gRPC request, WebSocket message or stream line / individual conversion response | 32 KiB / 128 KiB |
| Server defaults | 60 calls per 60 seconds per instance, up to 8 in flight, 64 open connections, 60 seconds idle |
| JSON Lines over HTTP or JSON-RPC array | 16 calls per batch within the 32 KiB request limit |
| Exact powers and roots | Absolute integer exponent or root degree up to 32, at most 4096 bits per rational component |
| Evaluation | 100,000 steps, 10,000 indexed iterations, derivative order up to 32, up to 512 symbolic nodes or aggregate cells |

Resource checks report `limit_exceeded`. Deployments should also apply OS and proxy limits. Tests cover every advertised combination, invalid input, collisions and `needs_context` retries. Rule and package versions evolve independently.
