# Windows UI Automation smoke check. Only controls the child process started here.
param([string] $Desk = (Join-Path $PSScriptRoot '..\..\dist\WitchUI Desk 0.9.exe'))
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class WitchDisplay {
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr mode);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int w, int h, uint flags);
}
'@
$before = [WitchDisplay]::SetThreadDpiAwarenessContext([IntPtr](-4))
$process = $null
function Wait-WitchControl([scriptblock] $lookup) {
    for ($i = 0; $i -lt 80; $i++) {
        $result = & $lookup
        if ($result) { return $result }
        Start-Sleep -Milliseconds 100
    }
    throw 'UI Automation element or value timed out'
}
function Find-WitchControl([string] $label) {
    $all = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants,
        [System.Windows.Automation.Condition]::TrueCondition)
    foreach ($element in $all) {
        if ($element.Current.Name.Contains($label)) { return $element }
    }
}
try {
    $process = Start-Process -FilePath $Desk -PassThru
    $hwnd = Wait-WitchControl {
        $process.Refresh()
        if ($process.MainWindowHandle -ne [IntPtr]::Zero) { $process.MainWindowHandle }
    }
    $window = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
    $create = Wait-WitchControl { Find-WitchControl '新建任务' }
    $create.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    $field = Wait-WitchControl { Find-WitchControl '输入任务名称' }
    $field.SetFocus()
    $pattern = $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
    $content = '中文入力👩‍💻A'
    $pattern.SetValue($content)
    Wait-WitchControl { $pattern.Current.Value -ceq $content } | Out-Null
    $scales = @()
    foreach ($screen in [System.Windows.Forms.Screen]::AllScreens) {
        $a = $screen.WorkingArea
        if (-not [WitchDisplay]::SetWindowPos($hwnd,[IntPtr]::Zero,$a.Left+8,$a.Top+8,$a.Width-16,$a.Height-16,4)) {
            throw 'Window move failed'
        }
        Start-Sleep -Milliseconds 450
        $dpi = [WitchDisplay]::GetDpiForWindow($hwnd)
        $scales += $dpi
        $bounds = $field.Current.BoundingRectangle
        if ($pattern.Current.Value -cne $content -or -not $field.Current.HasKeyboardFocus) {
            throw 'Text or focus changed across displays'
        }
        if ([Math]::Abs($bounds.Width - (416*$dpi/96)) -gt 3) { throw 'DPI geometry mismatch' }
        Write-Output "DPI=$dpi field=$bounds"
    }
    if (($scales | Sort-Object -Unique | Measure-Object).Count -lt 2) {
        Write-Warning 'No mixed-DPI pair. Cross-scale test remains open.'
    }
    $save = Wait-WitchControl { Find-WitchControl '创建任务' }
    $save.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Wait-WitchControl { Find-WitchControl $content } | Out-Null
    Write-Output 'UIA actions and Unicode value round trip passed. Physical IME testing is separate.'
} finally {
    if ($null -ne $process -and -not $process.HasExited) { $null = $process.CloseMainWindow() }
    if ($before -ne [IntPtr]::Zero) { $null = [WitchDisplay]::SetThreadDpiAwarenessContext($before) }
}
