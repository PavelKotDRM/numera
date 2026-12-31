#requires -Version 7.0
# Validate both output profiles and the visible offline gallery against a
# local copy of https://www.w3.org/Math/XMLSchema/mathml3/. No network I/O.
param(
    [Parameter(Mandatory)][string]$SchemaDirectory,
    [Parameter(Mandatory)][string]$Cli
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = (Resolve-Path -LiteralPath $Cli).Path
$dir = (Resolve-Path -LiteralPath $SchemaDirectory).Path
$namespace = 'http://www.w3.org/1998/Math/MathML'
$resolver = [System.Xml.Resolvers.XmlPreloadedResolver]::new([System.Xml.Resolvers.XmlKnownDtds]::None)
foreach ($part in 'mathml3', 'mathml3-common', 'mathml3-content', 'mathml3-presentation', 'mathml3-strict-content') {
    $file = Join-Path $dir "$part.xsd"
    $resolver.Add([uri]$file, [System.IO.File]::ReadAllBytes($file))
}
$schemas = [System.Xml.Schema.XmlSchemaSet]::new()
$schemas.XmlResolver = $resolver
[void]$schemas.Add($namespace, ([uri](Join-Path $dir 'mathml3.xsd')).AbsoluteUri)
$schemas.Compile()
$settings = [System.Xml.XmlReaderSettings]::new()
$settings.Schemas = $schemas
$settings.ValidationType = [System.Xml.ValidationType]::Schema
$settings.XmlResolver = $null
$settings.DtdProcessing = [System.Xml.DtdProcessing]::Prohibit

function Test-NumeraMathmlDocument([string]$Text, [string]$Label) {
    $reader = [System.Xml.XmlReader]::Create([System.IO.StringReader]::new($Text), $settings)
    try {
        [void]$reader.MoveToContent()
        if ($reader.LocalName -ne 'math' -or $reader.NamespaceURI -ne $namespace) {
            throw 'Wrong root or namespace'
        }
        while ($reader.Read()) {}
    }
    catch {
        throw "$Label $($_.Exception.Message) $Text"
    }
    finally {
        $reader.Dispose()
    }
}

$html = Get-Content -Raw -Encoding utf8 -LiteralPath (Join-Path $root 'Docs/examples.html')
$display = [regex]::Matches($html, '<math display="block".*?</math>')
$cards = [regex]::Matches($html, '(?s)<article .*?</article>')
if ($cards.Count -ne 30 -or $display.Count -ne 2 * $cards.Count) {
    throw 'Incomplete offline gallery'
}
foreach ($formula in $display) {
    Test-NumeraMathmlDocument $formula.Value 'Gallery'
}
$cases = @(
    $commas = Join-Path $root 'tests/fixtures/formula_decimal_commas.tsv'
    $examples = @(Import-Csv -Encoding utf8 -Delimiter ([char]9) -LiteralPath $commas)
    if ($examples.Count -ne 83) { throw 'Incomplete decimal separator fixture' }
    foreach ($row in $examples) {
        @{ input = $row.formula; kind = 'expression'; locale = 'ru-RU'; mode = 'source' }
    }
    $calls = Join-Path $root 'tests/fixtures/content_named_calls.tsv'
    $aliases = @(Import-Csv -Encoding utf8 -Delimiter ([char]9) -LiteralPath $calls)
    if ($aliases.Count -ne 53) { throw 'Incomplete Content MathML fixture' }
    foreach ($row in $aliases) {
        foreach ($lang in 'ru-RU', 'en-US', 'zh-CN') {
            @{ input = $row.formula; kind = 'expression'; locale = $lang; mode = 'source' }
        }
    }
    foreach ($src in 'x_2', 'x_{i+1}^2', 'x_{i,j}', 'CO_2', 'x_{k_{i}}',
             'apply(f_2;grad(x_2))', 'apply(operator("plus");x_1;x_2)', 'x_{transpose(x)}',
             'plus(x_1;y_2;z_3)', 'moment(x_2)', 'moment(degree(1);x_2)', 'grad(x_2;x_2^2)',
             'moment(momentabout(0);x_2)', 'int(bvar(x);x^2)', 'selector(x;degree(2))') {
        @{ input = $src; kind = 'expression'; locale = 'ru-RU'; mode = 'source' }
    }
    foreach ($src in 'x=1,20+2.30', '3!‼', 'x→∞⁺', 'x^{x_1}', 'floor(x,y)', 'frac(1;frac(2;x²))') {
        @{ input = $src; kind = 'expression'; locale = 'ru-RU'; mode = 'source' }
    }
    $content = Join-Path $root 'tests/fixtures/content.tsv'
    foreach ($row in (Import-Csv -Encoding utf8 -Delimiter ([char]9) -LiteralPath $content -Header 'name','expr','want')) {
        if ($row.name.StartsWith('#')) { continue }
        @{ input = $row.expr; kind = 'expression'; form = if ($row.want -eq '—') { 'words' } else { 'evaluate' } }
    }
    $notation = Join-Path $root 'tests/fixtures/notation.tsv'
    foreach ($row in (Import-Csv -Encoding utf8 -Delimiter ([char]9) -LiteralPath $notation)) {
        @{ input = $row.latex; kind = $row.kind; syntax = 'latex'; form = 'content_mathml' }
    }
    foreach ($card in $cards) {
        $src = [regex]::Match($card.Value,'data-format="0">.*?<code>(.*?)</code>').Groups[1].Value
        $bindings = [regex]::Match($card.Value,'<p class="binding">.*?<code>(.*?)</code>').Groups[1].Value
        $ctx = @{}
        if ($bindings) { $ctx.bindings = [System.Net.WebUtility]::HtmlDecode($bindings) }
        @{ input = [System.Net.WebUtility]::HtmlDecode($src); kind = 'expression'; form = 'evaluate'; context = $ctx }
    }
)
$checked = 0
$oldEncoding = [Console]::OutputEncoding
try {
    [Console]::OutputEncoding = $OutputEncoding = [System.Text.UTF8Encoding]::new($false)
    foreach ($profile in 'standard', 'strict') {
        $requests = foreach ($case in $cases) {
            $case.locale ??= 'en-US'
            $case.mode ??= 'value'
            if ($null -eq $case.context) { $case.context = @{} }
            $case.context.content_profile = $profile
            $case | ConvertTo-Json -Compress
        }
        $rows = @($requests | & $exe batch)
        if ($LASTEXITCODE -ne 0 -or $rows.Count -ne $cases.Count) { throw 'Batch failed' }
        $i = 0
        foreach ($row in $rows) {
            $i++
            $output = $row | ConvertFrom-Json
            if (!$output.notation) { throw "Missing notation for $profile case $i $row" }
            foreach ($notation in @($output.notation, $output.evaluation.notation)) {
                if (!$notation) { continue }
                foreach ($xml in @($notation.mathml, $notation.content_mathml)) {
                    Test-NumeraMathmlDocument $xml "$profile case $i"
                    $checked++
                }
            }
        }
    }
}
finally {
    [Console]::OutputEncoding = $oldEncoding
}
Write-Output "MathML 3 XSD passed for $checked exports and $($display.Count) displayed formulas."
