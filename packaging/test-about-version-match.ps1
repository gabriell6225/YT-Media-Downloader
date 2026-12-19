#requires -Version 5.1
param([string]$SourcePath = (Join-Path $PSScriptRoot 'assert-version-uia.ps1'))
$ErrorActionPreference = 'Stop'

# Parse the actual matcher without launching the app, loading UIA or touching the clipboard.
$tokens = $null
$errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($SourcePath, [ref]$tokens, [ref]$errors)
if ($errors.Count) { throw ($errors | ForEach-Object { $_.Message }) }
$normalize = $ast.Find({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Normalize-UiText' }, $true)
$about = $ast.Find({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Read-AboutVersion' }, $true)
$matcher = $about.Find({ param($n)
    $n -is [System.Management.Automation.Language.InvokeMemberExpressionAst] -and
        $n.Member.Value -eq 'Equals' -and $n.Extent.Text.Contains('OrdinalIgnoreCase')
}, $true)
if (!$normalize -or !$matcher) { throw 'About title comparison was not found.' }
. ([scriptblock]::Create($normalize.Extent.Text))
$compare = [scriptblock]::Create($matcher.Extent.Text)

$archive = 'Versão 0.9.10 · Candidata'
$current = 'Versão 1.0.0'
$cases = @(
    @{ Actual='VERSÃO 0.9.10 · CANDIDATA'; Expected=$archive; Match=$true }
    @{ Actual='VERSÃO 0.9.11 · CANDIDATA'; Expected=$archive; Match=$false }
    @{ Actual='VERSÃO 0.9.10 • CANDIDATA'; Expected=$archive; Match=$false }
    @{ Actual='VERSÃO 0.9.10 · PORTÁTIL'; Expected=$archive; Match=$false }
    @{ Actual='VERSÃO 0.9.10'; Expected=$archive; Match=$false }
    @{ Actual='VERSÃO 1.0.0'; Expected=$current; Match=$true }
    @{ Actual='VERSÃO 1.0.0 · CANDIDATA'; Expected=$current; Match=$false }
)
foreach ($case in $cases) {
    $reading = Normalize-UiText $case.Actual
    $Expected = $case.Expected
    if ((& $compare) -ne $case.Match) { throw "Unexpected match for '$reading' against '$Expected'." }
}
"About title equality: $($cases.Count) offline checks passed."
