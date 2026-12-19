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
try { [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false) } catch [System.IO.IOException] {}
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
function Send-FocusedEnter($Button, [string]$Name) {
    $current = $Button.Current
    $patterns = $Button.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName }
    $details = "id=$($current.AutomationId); type=$($current.ControlType.ProgrammaticName); " +
        "enabled=$($current.IsEnabled); focusable=$($current.IsKeyboardFocusable); patterns=$($patterns -join ',')"
    try {
        if (!$current.IsEnabled -or !$current.IsKeyboardFocusable -or $current.IsOffscreen) {
            throw 'The visible button cannot take keyboard focus.'
        }
        if (!('YtmPackageUiFocus' -as [type])) {
            Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class YtmPackageUiFocus {
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint owner);

    public static bool IsOwnedBy(IntPtr hwnd, uint pid) {
        uint owner;
        return hwnd != IntPtr.Zero && GetWindowThreadProcessId(hwnd, out owner) != 0 && owner == pid;
    }
}
'@
        }
        if (![YtmPackageUiFocus]::IsOwnedBy($appHwnd, $AppId)) { throw 'App no longer owns the target HWND.' }
        if ([YtmPackageUiFocus]::GetForegroundWindow() -ne $appHwnd) {
            # Ask Windows normally; do not send input if the request is refused.
            [void][YtmPackageUiFocus]::SetForegroundWindow($appHwnd)
        }
        $null = Wait-Ui { [YtmPackageUiFocus]::GetForegroundWindow() -eq $appHwnd } 'packaged window in foreground' 3
        $Button.SetFocus()
        $focusedButton = {
            $focused = [System.Windows.Automation.AutomationElement]::FocusedElement
            $null -ne $focused -and [System.Windows.Automation.Automation]::Compare($Button, $focused) -and
                $Button.Current.IsEnabled -and !$Button.Current.IsOffscreen -and
                [YtmPackageUiFocus]::IsOwnedBy($appHwnd, $AppId) -and
                [YtmPackageUiFocus]::GetForegroundWindow() -eq $appHwnd
        }
        $null = Wait-Ui $focusedButton "keyboard focus on '$Name'" 3
        if (!(& $focusedButton)) { throw 'Focus changed before Enter could be sent.' }
        [Windows.Forms.SendKeys]::SendWait('{ENTER}')
        "Sent Enter to verified button '$Name' ($details)."
    } catch {
        throw "No usable native action for '$Name' ($details): $($_.Exception.Message)"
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
    [object]$pattern = $null
    if ($button.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        $pattern.Invoke()
        "Requested '$Name' via UIA Invoke."
    } elseif ($Name -eq 'Mais opções' -and
        $button.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern)) {
        $pattern.Expand()
        "Requested '$Name' via UIA Expand."
    } else {
        Send-FocusedEnter $button $Name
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
$packagedWindow = Wait-Ui {
    $app.Refresh()
    if ($app.HasExited) { throw "Application exited before the UI check: $($app.ExitCode)" }
    $handle = $app.MainWindowHandle
    if ($handle -and $app.Responding -and $app.MainWindowTitle -eq 'YT-Media-Downloader') {
        $element = [System.Windows.Automation.AutomationElement]::FromHandle($handle)
        if ($null -ne $element) { [pscustomobject]@{ Handle = $handle; Element = $element } }
    }
} 'responsive packaged window' 20
$window = $packagedWindow.Element
$appHwnd = $packagedWindow.Handle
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
