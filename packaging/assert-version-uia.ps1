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

function Find-Button([string]$Name, [string]$Identifier = '', $Scope = $null) {
    if ($null -eq $Scope) { $Scope = $window }
    Wait-Ui {
        if ($Identifier) {
            $matchesById = @(Find-Visible $Scope ([System.Windows.Automation.AutomationElement]::AutomationIdProperty) $Identifier -Button)
            if ($matchesById.Count -eq 1) { return $matchesById[0] }
        }
        $matchesByName = @(Find-Visible $Scope ([System.Windows.Automation.AutomationElement]::NameProperty) $Name -Button)
        if ($matchesByName.Count -eq 1) { return $matchesByName[0] }
    } "button $Name"
}
function Click-Button([string]$Name, [string]$Identifier = '') {
    $button = Find-Button $Name $Identifier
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

function Get-TabToggle($Button, [string]$Name) {
    [object]$pattern = $null
    if (!$Button.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) {
        $supported = $Button.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName }
        throw "Settings tab '$Name' does not expose a native toggle state (patterns=$($supported -join ','))."
    }
    $pattern
}
function Select-SettingsTab([string]$Name, [string]$Identifier, [string]$PreviousName = '', [string]$PreviousIdentifier = '') {
    $target = Get-TabToggle (Find-Button $Name $Identifier) $Name
    $previous = if ($PreviousName) { Get-TabToggle (Find-Button $PreviousName $PreviousIdentifier) $PreviousName }
    $before = $target.Current.ToggleState
    $beforeText = "$Name=$before"
    if ($previous) { $beforeText += "; $PreviousName=$($previous.Current.ToggleState)" }
    "Tabs before action: $beforeText."
    if ($before -ne [System.Windows.Automation.ToggleState]::Off -or
        ($previous -and $previous.Current.ToggleState -ne [System.Windows.Automation.ToggleState]::On)) {
        throw 'The settings tabs were not in the expected pre-navigation state.'
    }
    $target.Toggle()
    try {
        $null = Wait-Ui {
            $target.Current.ToggleState -eq [System.Windows.Automation.ToggleState]::On -and
                (!$previous -or $previous.Current.ToggleState -eq [System.Windows.Automation.ToggleState]::Off)
        } "tab selection for '$Name'"
    } catch {
        $observed = "$Name=$($target.Current.ToggleState)"
        if ($previous) { $observed += "; $PreviousName=$($previous.Current.ToggleState)" }
        throw "Tab action did not verify selection: $observed."
    }
    $afterText = "$Name=On"
    if ($previous) { $afterText += "; $PreviousName=Off" }
    "Tabs after native Toggle: $afterText."
}

function Normalize-UiText([string]$Text) { ($Text -replace '\s+', ' ').Trim() }

function Get-VisibleTextLeaves($Node, [int]$Depth = 0) {
    if ($Depth -gt 5 -or $Node.Current.IsOffscreen) { return }
    $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
    $child = $walker.GetFirstChild($Node)
    if ($null -eq $child) {
        if ($Node.Current.Name) { $Node.Current.Name }
        return
    }
    for ($i = 0; $null -ne $child -and $i -lt 16; $i++) {
        Get-VisibleTextLeaves $child ($Depth + 1)
        $child = $walker.GetNextSibling($child)
    }
}

function Find-LegacyVersionHeading($Landmark) {
    # Old markup: About heading, Windows x64 paragraph, then a card whose
    # first child is the version heading. Only follow this local sibling pair.
    $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
    $branch = $Landmark
    for ($i = 0; $null -ne $branch -and $i -lt 4; $i++) {
        $prior = $walker.GetPreviousSibling($branch)
        if ($null -ne $prior -and !$prior.Current.IsOffscreen -and
            $prior.Current.ControlType -ne [System.Windows.Automation.ControlType]::Button) {
            $title = Normalize-UiText (@(Get-VisibleTextLeaves $prior) -join ' ')
            if ($prior.Current.Name -ceq 'Sobre' -or $title -ceq 'Sobre') {
                $card = $walker.GetNextSibling($branch)
                if ($null -eq $card -or $card.Current.IsOffscreen) { return }
                if ($card.Current.Name -cmatch '^Versão(?:\s|$)' -or
                    $card.Current.LocalizedControlType -match '^(heading|cabeçalho|título)$' -or
                    $card.Current.ControlType -eq [System.Windows.Automation.ControlType]::Text) {
                    return $card  # a provider may flatten the card and expose the heading directly
                }
                $heading = $walker.GetFirstChild($card)
                if ($null -ne $heading -and !$heading.Current.IsOffscreen) { return $heading }
                return
            }
        }
        $branch = $walker.GetParent($branch)
    }
}

function Get-AboutVersionReadings($Heading) {
    # Each reading is from this heading, never from the whole dialog.
    if ($Heading.Current.Name) { Normalize-UiText $Heading.Current.Name }
    [object]$textPattern = $null
    if ($Heading.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern, [ref]$textPattern)) {
        $visible = @($textPattern.GetVisibleRanges() | ForEach-Object { $_.GetText(120) })
        if ($visible.Count) { Normalize-UiText ($visible -join ' ') }
    }
    $leaves = @(Get-VisibleTextLeaves $Heading)
    if ($leaves.Count) { Normalize-UiText ($leaves -join ' ') }
}

function Read-AboutVersion([string]$Expected) {
    $landmarks = @(Wait-Ui {
        Find-Visible $window ([System.Windows.Automation.AutomationElement]::NameProperty) 'YT-Media-Downloader para Windows x64' |
            Select-Object -First 3
    } 'About-only content landmark')
    'About pane: unique Windows x64 description is visible.'
    $observation = [pscustomobject]@{ Heading = $false; Readings = @() }
    try {
        $value = Wait-Ui {
            if ($LegacyProbe) {
                $heading = $landmarks | ForEach-Object { Find-LegacyVersionHeading $_ } | Select-Object -First 1
            } else {
                $matches = @(Find-Visible $window ([System.Windows.Automation.AutomationElement]::AutomationIdProperty) 'aboutVersion')
                $heading = if ($matches.Count -eq 1) { $matches[0] }
            }
            if ($null -eq $heading) { return }
            $observation.Heading = $true
            $observation.Readings = @(Get-AboutVersionReadings $heading | Select-Object -Unique -First 3)
            # The About heading is styled with uppercase typography in dialogs.css.
            foreach ($reading in $observation.Readings) {
                if ([string]::Equals($reading, (Normalize-UiText $Expected), [StringComparison]::OrdinalIgnoreCase)) {
                    return $reading
                }
            }
        } "exact displayed About version '$Expected'"
        $value
    } catch {
        $readings = @($observation.Readings | ForEach-Object { $_.Substring(0, [Math]::Min(100, $_.Length)) })
        throw "About version was not verified: scoped heading=$($observation.Heading); visible readings=[$($readings -join ' | ')]. Expected '$Expected'."
    }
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
Select-SettingsTab 'Atualizações' 'updatesTab'
"Updates: $(Read-Displayed "Versão $Version · $suffix" 12)"
Select-SettingsTab 'Sobre' '' 'Atualizações' 'updatesTab'
$about = if ($LegacyProbe) { 'Versão 0.9.10 · Candidata' } else { "Versão $Version" }
"About: $(Read-AboutVersion $about)"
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
