# Takes the pictures for the README from the demo window.
#   powershell -ExecutionPolicy Bypass -File tools\pictures.ps1 [-Out folder] [-Only filters]
param([string]$Out = "assets\screenshots", [string]$Only = "", [string]$Exe = "target\release\screenlut.exe")
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L, T, R, B; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr w, out Rect r);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr w, IntPtr dc, uint flags);
}
"@
[void][Win]::SetProcessDPIAware()
New-Item -ItemType Directory -Force $Out | Out-Null
$temp = Join-Path $env:TEMP "screenlut-pictures"
New-Item -ItemType Directory -Force $temp | Out-Null
$env:SCREENLUT_HOME = $temp

$shots = @(
    @("filters", "filters", ""), @("one-screen", "filters", "SCREENLUT_DEMO_ONE=1"),
    @("built-in", "filters", "SCREENLUT_DEMO_LOCKED=1"), @("changed", "filters", "SCREENLUT_DEMO_CHANGED=1"),
    @("question", "filters", "SCREENLUT_DEMO_QUESTION=1"),
    @("wheels", "filters", "SCREENLUT_DEMO_PART=wheels"),
    @("single-colours", "filters", "SCREENLUT_DEMO_PART=single"),
    @("monitor-default", "filters", "SCREENLUT_DEMO_PLAIN=1"), @("narrow", "tune", "SCREENLUT_DEMO_NARROW=1"),
    @("settings", "app", ""), @("check", "check", ""),
    @("light", "filters", "SCREENLUT_DEMO_LIGHT=1"), @("welcome", "filters", "SCREENLUT_DEMO_WELCOME=1")
)
foreach ($shot in $shots) {
    $name, $page, $switch = $shot
    if ($Only -and $Only -ne $name) { continue }
    if ($switch) { $variable, $value = $switch -split "="; Set-Item "env:$variable" $value }
    $p = Start-Process $Exe "--demo --page $page" -PassThru
    if ($switch) { Remove-Item "env:$variable" }
    # The first window of a program can be a helper without a size
    $r = New-Object Win+Rect
    for ($i = 0; $i -lt 200 -and $r.R -lt 400; $i++) {
        Start-Sleep -Milliseconds 100
        $p.Refresh()
        [void][Win]::GetClientRect($p.MainWindowHandle, [ref]$r)
    }
    Start-Sleep -Milliseconds 2500
    $image = New-Object Drawing.Bitmap $r.R, $r.B
    $g = [Drawing.Graphics]::FromImage($image)
    $dc = $g.GetHdc()
    # 3: only the inside of the window, drawn by the graphics card
    [void][Win]::PrintWindow($p.MainWindowHandle, $dc, 3)
    $g.ReleaseHdc($dc); $g.Dispose()
    $image.Save((Join-Path (Resolve-Path $Out) "$name.png")); $image.Dispose()
    Stop-Process $p
    "$name $($r.R) x $($r.B)"
}
