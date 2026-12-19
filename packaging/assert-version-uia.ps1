#requires -Version 5.1
param(
    [Parameter(Mandatory)][int]$AppId,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][ValidateSet('installed','portable')][string]$Edition,
    [switch]$LegacyProbe
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'This is a GitHub-hosted packaging check, not a tool for a user desktop.'
}
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes,System.Windows.Forms

function Wait-Ui([scriptblock]$Query, [string]$Label, [int]$Seconds = 8) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    do {
        try {
            $value = & $Query
            if ($null -ne $value -and ($value -isnot [bool] -or $value)) { return $value }
        } catch [System.Windows.Automation.ElementNotAvailableException] {
            # Chromium may rebuild an accessibility node during navigation.
        } catch [System.Runtime.InteropServices.ExternalException] {
            # The clipboard may be briefly held by another process.
        }
        Start-Sleep -Milliseconds 200
    } while ($watch.Elapsed.TotalSeconds -lt $Seconds)
    throw "Timed out waiting for $Label ($Edition)."
}

function Find-Visible($Scope, $Property, [string]$Value, [switch]$Button) {
    $condition = [System.Windows.Automation.PropertyCondition]::new($Property, $Value)
    foreach ($element in $Scope.FindAll([System.Windows.Automation.TreeScope]::Descendants, $condition)) {
        if ($Button) {
            $type = $element.Current.ControlType
            if (!$element.Current.IsEnabled -or
                ($type -ne [System.Windows.Automation.ControlType]::Button -and
                 $type -ne [System.Windows.Automation.ControlType]::SplitButton)) { continue }
            $scroll = $null
            if ($element.Current.IsOffscreen -and
                $element.TryGetCurrentPattern([System.Windows.Automation.ScrollItemPattern]::Pattern, [ref]$scroll)) {
                $scroll.ScrollIntoView()
            }
        }
        if (!$element.Current.IsOffscreen) { $element }
    }
}
function Click-Button([string]$Name, [string]$Identifier = '', $Scope = $null) {
    if ($null -eq $Scope) { $Scope = $window }
    $button = Wait-Ui {
        if ($Identifier) {
            $matchesById = @(Find-Visible $Scope ([System.Windows.Automation.AutomationElement]::AutomationIdProperty) $Identifier -Button)
            if ($matchesById.Count -eq 1) { return $matchesById[0] }
        }
        $matchesByName = @(Find-Visible $Scope ([System.Windows.Automation.AutomationElement]::NameProperty) $Name -Button)
        if ($matchesByName.Count -eq 1) { return $matchesByName[0] }
    } "button $Name"
    $pattern = $null
    if ($button.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        $pattern.Invoke()
    } elseif ($Name -eq 'Mais opções' -and
        $button.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern)) {
        $pattern.Expand()
    } else {
        throw "Button has no native action: $Name."
    }
}
function Read-Displayed([string]$Expected, [int]$Seconds = 8) {
    $element = Wait-Ui {
        Find-Visible $window ([System.Windows.Automation.AutomationElement]::NameProperty) $Expected |
            Select-Object -First 1
    } "displayed text '$Expected'" $Seconds
    $element.Current.Name
}

$app = Get-Process -Id $AppId
$temp = (Get-Item -LiteralPath $env:RUNNER_TEMP).FullName.TrimEnd('\') + '\'
if ($app.SessionId -ne (Get-Process -Id $PID).SessionId -or
    $app.ProcessName -ne 'yt-media-downloader' -or !$app.Path.StartsWith($temp, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'The target is not the packaged app in this Windows session.'
}
$window = Wait-Ui {
    $app.Refresh()
    if ($app.HasExited) { throw "Application exited before the UI check: $($app.ExitCode)" }
    if ($app.MainWindowHandle -and $app.Responding -and $app.MainWindowTitle -eq 'YT-Media-Downloader') {
        [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
    }
} 'responsive packaged window' 20
if ($window.Current.ProcessId -ne $AppId) { throw 'Accessibility root belongs to a different process.' }
"Attached to packaged window through native UI Automation ($Edition)."

$uiVersion = if ($LegacyProbe) { '0.9.10' } else { $Version }
$suffix = if ($Edition -eq 'portable') { 'Portátil' } else { 'Windows x64' }
Click-Button 'Configurações' 'settings'
Click-Button 'Atualizações' 'updatesTab'
"Updates: $(Read-Displayed "Versão $Version · $suffix" 12)"
Click-Button 'Sobre'
$about = if ($LegacyProbe) { 'Versão 0.9.10 · Candidata' } else { "Versão $Version" }
"About: $(Read-Displayed $about)"
Click-Button 'Fechar' 'dismiss'
$null = Read-Displayed 'QA version fixture'
Click-Button 'Mais opções'
Click-Button 'Detalhes' 'details'
$report = Read-Displayed "YT-Media-Downloader v$uiVersion · Desempenho"
"Details: $report"

if ($LegacyProbe) {
    'Legacy negative control observed: About/Details = 0.9.10; Updates = 1.0.0. Not a pass for issue #25.'
} else {
    # Use the real Windows clipboard; the sentinel prevents a stale value from passing.
    $sentinel = 'ytm-uia-before-' + [guid]::NewGuid().ToString('N')
    $null = Wait-Ui { [Windows.Forms.Clipboard]::SetText($sentinel); $true } 'clipboard sentinel'
    Click-Button 'Copiar diagnóstico sem dados pessoais' 'copyTiming'
    $null = Read-Displayed 'Diagnóstico copiado'
    $null = Wait-Ui { [Windows.Forms.Clipboard]::GetText() -ceq $report } 'exact Windows clipboard text'
    "$($Edition): About, Updates, Details and exact Windows clipboard passed ($Version)."
}
