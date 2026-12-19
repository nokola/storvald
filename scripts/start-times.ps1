# Times a start of Storvald's window on Windows, on ONE clock: from the
# moment Windows made the process to the window shown and to each of
# TurboDot's start lines. Another program can be timed beside it.
#
# Needed because TurboDot's own clock starts at its first line, after
# Windows has loaded the program, and a clock started by the caller
# starts before the process exists. Neither can be set beside another
# program's start.
#
# Build first, from the repository's root:
#   cargo build -p storvald --release
#   cargo build -p storvald --release --example start_lines
#
# Usage:
#   pwsh scripts\start-times.ps1
#   pwsh scripts\start-times.ps1 -Runs 20 -Compare C:\Windows\System32\notepad.exe -CompareClass Notepad
#   pwsh scripts\start-times.ps1 -AsLeft D:\trial\one,D:\trial\many
#
# -AsLeft: folders to start in, each as `%LOCALAPPDATA%` of a PC of its own:
# `<folder>\Storvald\tabs.json` says which project opens, with which files
# side by side. Then start_lines.exe alone is timed, once for each. Each run
# writes how its window was left there, as a start by hand does.
#
# Each program's window opens and is closed -Runs times. A run's first
# start is printed and left out of the medians: it reads the program
# from the disk.
#
# "first wait for input" is Windows' own mark (WaitForInputIdle). A
# TurboDot program never gives it, so its page's time is the line
# `first gpu frame`.
param(
    [int]$Runs = 10,
    [string]$Compare = "",
    [string]$CompareClass = "Notepad",
    [string]$Log = "",
    [string[]]$AsLeft = @()
)
$src = @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public static class StartClock {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);

    public class Result {
        public double Shown = -1, Idle = -1;
        public string Size = "";
        public List<KeyValuePair<double, string>> Lines = new List<KeyValuePair<double, string>>();
        public bool Killed;
    }

    // Every time is read from the system's clock and set against the
    // process's creation time as the kernel recorded it.
    public static Result Run(string exe, string windowClass, string lastLine, int timeoutMs, string asLeft = "") {
        SetThreadDpiAwarenessContext(new IntPtr(-4));
        var r = new Result();
        var psi = new ProcessStartInfo(exe); psi.UseShellExecute = false; psi.RedirectStandardError = true;
        if (asLeft != "") { psi.Arguments = "--as-left"; psi.EnvironmentVariables["LOCALAPPDATA"] = asLeft; }
        var p = new Process(); p.StartInfo = psi;
        var arrived = new List<KeyValuePair<DateTime, string>>();
        object gate = new object();
        p.ErrorDataReceived += (s, e) => { if (e.Data != null) lock (gate) arrived.Add(new KeyValuePair<DateTime, string>(DateTime.UtcNow, e.Data)); };
        p.Start();
        p.BeginErrorReadLine();
        DateTime made = p.StartTime.ToUniversalTime();
        var idle = new Thread(() => { try { if (p.WaitForInputIdle()) r.Idle = (DateTime.UtcNow - made).TotalMilliseconds; } catch (Exception) { } });
        idle.IsBackground = true; idle.Start();
        uint pid = (uint)p.Id;
        IntPtr main = IntPtr.Zero;
        var sw = Stopwatch.StartNew();
        double doneAt = -1;
        while (sw.ElapsedMilliseconds < timeoutMs && !p.HasExited) {
            if (r.Shown < 0) {
                EnumWindows((h, l) => {
                    uint wp; GetWindowThreadProcessId(h, out wp);
                    if (wp != pid || !IsWindowVisible(h)) return true;
                    var cn = new StringBuilder(128); GetClassName(h, cn, 128);
                    if (cn.ToString() != windowClass) return true;
                    r.Shown = (DateTime.UtcNow - made).TotalMilliseconds;
                    RECT w; GetWindowRect(h, out w);
                    r.Size = (w.R - w.L) + "x" + (w.B - w.T);
                    main = h;
                    return false;
                }, IntPtr.Zero);
                continue;
            }
            bool sawLast = lastLine == "" ? r.Idle >= 0 : false;
            if (lastLine != "") lock (gate) foreach (var e in arrived) if (e.Value.Contains(lastLine)) sawLast = true;
            if (sawLast) {
                if (doneAt < 0) doneAt = sw.Elapsed.TotalMilliseconds;
                if (sw.Elapsed.TotalMilliseconds - doneAt > 300) break;
            }
            Thread.Sleep(1);
        }
        if (main != IntPtr.Zero) PostMessage(main, 0x0010, IntPtr.Zero, IntPtr.Zero);
        if (!p.WaitForExit(3000)) { try { p.Kill(); } catch (Exception) { } r.Killed = true; }
        lock (gate) foreach (var e in arrived) r.Lines.Add(new KeyValuePair<double, string>((e.Key - made).TotalMilliseconds, e.Value));
        return r;
    }
}
"@
Add-Type -TypeDefinition $src

function Get-Median([double[]]$Values) {
    $sorted = @($Values | Sort-Object)
    if ($sorted.Count -eq 0) { return [double]::NaN }
    $middle = [int][math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { $sorted[$middle] } else { ($sorted[$middle - 1] + $sorted[$middle]) / 2 }
}
function Write-Line($Text) { $Text; if ($Log) { Add-Content -Path $Log -Value $Text } }
function Get-Spread([double[]]$Values) {
    if ($Values.Count -eq 0) { return 'none' }
    $m = $Values | Measure-Object -Minimum -Maximum
    '{0:F0} ms ({1:F0} to {2:F0})' -f (Get-Median $Values), $m.Minimum, $m.Maximum
}

$release = Join-Path (Split-Path $PSScriptRoot -Parent) 'target\release'
$programs = @()
if ($Compare) { $programs += @{ Name = (Split-Path $Compare -Leaf); Exe = $Compare; Class = $CompareClass; Last = '' } }
$programs += @{ Name = 'storvald.exe'; Exe = "$release\storvald.exe"; Class = 'Window Class'; Last = 'none' }
$programs += @{ Name = 'start_lines.exe (storvald.exe with its start lines)'; Exe = "$release\examples\start_lines.exe"; Class = 'Window Class'; Last = 'first gpu frame' }
if ($AsLeft) {
    $programs = foreach ($folder in $AsLeft) { @{ Name = "start_lines.exe --as-left, in $folder"; Exe = "$release\examples\start_lines.exe"; Class = 'Window Class'; Last = 'first gpu frame'; AsLeft = (Resolve-Path $folder).Path } }
}
foreach ($program in $programs) { if (-not (Test-Path $program.Exe)) { throw "not built: $($program.Exe) (see this script's first lines)" } }

if ($Log) { Set-Content -Path $Log -Value "== START TIMES $(Get-Date -Format s), $Runs runs each, times in ms from the process's making" }
# A start of something small first: the first call pays for this script's own loading.
[void][StartClock]::Run("$env:SystemRoot\System32\cmd.exe", 'none', '', 300)

$steps = @('main', 'cpu frame', 'on screen', 'window', 'gpu instance', 'adapter', 'gpu device', 'gpu adopted', 'first gpu frame')
foreach ($program in $programs) {
    Write-Line "=== $($program.Name)"
    $shown = @(); $idle = @(); $marks = @{}
    for ($run = 1; $run -le $Runs; $run++) {
        # storvald.exe prints no line and gives no wait mark: 1.5 s covers its start.
        $timeout = if ($program.Last -eq 'none') { 1500 } else { 6000 }
        $result = [StartClock]::Run($program.Exe, $program.Class, $program.Last, $timeout, [string]$program.AsLeft)
        $row = 'run {0,2}: window shown {1,6:F1}' -f $run, $result.Shown
        if ($result.Idle -ge 0) { $row += '  first wait for input {0,6:F1}' -f $result.Idle }
        # TurboDot writes `on screen` after the fact, right before its
        # line `window`: its time here is that line's arrival less the
        # two lines' distance on TurboDot's own clock.
        $onScreenMs = $null
        foreach ($line in $result.Lines) {
            $step = $null
            if ($line.Value -match 'TURBODOT_BOOT on screen at (\d+) ms') { $onScreenMs = [double]$Matches[1]; continue }
            if ($null -ne $onScreenMs -and $line.Value -match 'TURBODOT_BOOT window at (\d+) ms') {
                $onScreenAt = $line.Key - ([double]$Matches[1] - $onScreenMs)
                $row += '  on screen {0:F1}' -f $onScreenAt
                if ($run -gt 1) { if (-not $marks.ContainsKey('on screen')) { $marks['on screen'] = @() }; $marks['on screen'] += $onScreenAt }
            }
            if ($line.Value -match '^START_LINES main') { $step = 'main' }
            elseif ($line.Value -match 'TURBODOT_BOOT (cpu frame|window|gpu instance|gpu device|gpu adopted|first gpu frame) at \d+ ms') { $step = $Matches[1] }
            elseif ($line.Value -match 'TURBODOT_GPU .*\(adapter at \d+ ms\)') { $step = 'adapter' }
            if ($step) {
                $row += '  {0} {1:F1}' -f $step, $line.Key
                if ($run -gt 1) { if (-not $marks.ContainsKey($step)) { $marks[$step] = @() }; $marks[$step] += [double]$line.Key }
            }
        }
        if ($result.Killed) { $row += '  (did not close, ended)' }
        Write-Line $row
        if ($run -gt 1) { if ($result.Shown -ge 0) { $shown += $result.Shown }; if ($result.Idle -ge 0) { $idle += $result.Idle } }
        Start-Sleep -Milliseconds 700
    }
    Write-Line ("  runs 2 to {0}, median (least to most):" -f $Runs)
    Write-Line ("    window shown           {0}" -f (Get-Spread $shown))
    if ($idle.Count) { Write-Line ("    first wait for input   {0}" -f (Get-Spread $idle)) }
    $before = 0.0
    foreach ($step in $steps) {
        if ($marks.ContainsKey($step)) {
            $at = Get-Median $marks[$step]
            Write-Line ("    {0,-22} {1}, {2:F0} ms after the line before" -f $step, (Get-Spread $marks[$step]), ($at - $before))
            $before = $at
        }
    }
}
Write-Line '== START TIMES DONE'
