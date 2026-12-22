# Reads a running example's window as a screen reader does, through Windows'
# own UI Automation, and uses what it finds: presses a button, sets a slider.
#
# Needed because the crate's tests stop at AccessKit's door: only this sees
# that Windows gets the window's tree, and that an ask comes back in.
#
# Build first, from the repository's root:
#   cargo build -p turbodot-example-widgets
#
# Usage:
#   pwsh scripts\access-check.ps1
#   pwsh scripts\access-check.ps1 -Program target\debug\turbodot-example-tour.exe -ReadOnly -Press 'Shop: a model drawn with GPU calls'
#
# -ReadOnly: prints the tree of any program and stops there.
# -Press: presses the button with these words first.
#
# Sends no key and no mouse. The window opens for a few seconds.
param(
    [string]$Program = "target\debug\turbodot-example-widgets.exe",
    [switch]$ReadOnly,
    [string]$Press = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$automation = [System.Windows.Automation.AutomationElement]
$all = [System.Windows.Automation.Condition]::TrueCondition
$walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
$failures = 0

function Test-That([string]$What, [bool]$Is) {
    if ($Is) { "ok    $What" } else { "WRONG $What"; $script:failures++ }
}

function Get-Lines($Element, [int]$Depth) {
    $now = $Element.Current
    $kind = $now.ControlType.ProgrammaticName -replace '^ControlType\.', ''
    $line = ('  ' * $Depth) + $kind + " '" + $now.Name + "'"
    if (-not $now.IsEnabled) { $line += ' disabled' }
    $text = $null
    if ($now.ControlType -ne [System.Windows.Automation.ControlType]::Text -and $Element.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern, [ref]$text)) {
        $line += ' text: ' + ($text.DocumentRange.GetText(60) -replace "\r?\n", '|')
    }
    $line
    $child = $walker.GetFirstChild($Element)
    while ($null -ne $child) {
        Get-Lines $child ($Depth + 1)
        $child = $walker.GetNextSibling($child)
    }
}

# Waits until $Is says yes, two seconds at most.
function Wait-Until([scriptblock]$Is) {
    for ($i = 0; $i -lt 40; $i++) {
        if (& $Is) { return $true }
        Start-Sleep -Milliseconds 50
    }
    return $false
}

function Find-Named([string]$Name, $Kind) {
    $by = [System.Windows.Automation.PropertyCondition]::new($automation::NameProperty, $Name)
    $of = [System.Windows.Automation.PropertyCondition]::new($automation::ControlTypeProperty, $Kind)
    $script:window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.AndCondition]::new($by, $of))
}

$run = Start-Process -FilePath (Resolve-Path $Program) -PassThru
try {
    # winit has a second, hidden window, which is no Window to a reader.
    $byProcess = [System.Windows.Automation.AndCondition]::new([System.Windows.Automation.PropertyCondition]::new($automation::ProcessIdProperty, $run.Id), [System.Windows.Automation.PropertyCondition]::new($automation::ControlTypeProperty, [System.Windows.Automation.ControlType]::Window))
    $window = $null
    $isThere = Wait-Until { $script:window = $automation::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Children, $byProcess); $null -ne $script:window }
    Test-That 'the window is there' $isThere
    if (-not $isThere) { exit 1 }
    # The first question gets an empty window; the tree comes with the next frame.
    $asked = [System.Diagnostics.Stopwatch]::StartNew()
    $isRead = Wait-Until { $script:window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $all).Count -gt 10 }
    Test-That "its controls are there, $($asked.ElapsedMilliseconds) ms after the first question" $isRead
    if ($Press) {
        $button = Find-Named $Press ([System.Windows.Automation.ControlType]::Button)
        Test-That "there is a button '$Press'" ($null -ne $button)
        $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        Start-Sleep -Milliseconds 700
    }
    Get-Lines $window 0
    if (-not $ReadOnly) {
        $types = [System.Windows.Automation.ControlType]
        $plus = Find-Named '+' $types::Button
        $texts = { ($script:window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.PropertyCondition]::new($automation::ControlTypeProperty, $types::Text)) | ForEach-Object { $_.Current.Name }) -join '|' }
        $before = & $texts
        $plus.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        Test-That "a press on '+' changes the page's words" (Wait-Until { (& $texts) -ne $before })
        $slider = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.PropertyCondition]::new($automation::ControlTypeProperty, $types::Slider))
        $range = $slider.GetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern)
        $range.SetValue($range.Current.Maximum)
        Test-That "a slider set to its most ($($range.Current.Maximum)) stands there" (Wait-Until { $range.Current.Value -eq $range.Current.Maximum })
        $fast = Find-Named 'Fast' $types::RadioButton
        $pick = $fast.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern)
        $pick.Select()
        Test-That "'Fast' picked says so" (Wait-Until { $pick.Current.IsSelected })
        $fast.SetFocus()
        Test-That "'Fast' has the keyboard when asked to" (Wait-Until { $fast.Current.HasKeyboardFocus })
    }
} finally {
    if (-not $run.HasExited) {
        [void]$run.CloseMainWindow()
        if (-not $run.WaitForExit(3000)) { Stop-Process -Id $run.Id }
    }
}
"exit code of the program: $($run.ExitCode)"
if ($failures -gt 0) { "$failures WRONG"; exit 1 }
'all ok'
