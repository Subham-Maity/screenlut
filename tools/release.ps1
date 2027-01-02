# Builds the program and the installer into dist\.
#   powershell -ExecutionPolicy Bypass -File tools\release.ps1
#   ... -Pack <file>             adds the built-in filters of the author, which are not in this repository
#   ... -Trial                   only tries the build, without the check for private names. Never publish these files.
param([string]$Pack = "", [switch]$Trial)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot)

function Assert-Done([string]$What) {
    if ($LASTEXITCODE -ne 0) { throw "$What failed" }
}

$version = (Get-Content Cargo.toml | Select-String '^version = "(.*)"').Matches[0].Groups[1].Value
$dist = Join-Path (Get-Location) "dist"
if (Test-Path $dist) { Remove-Item $dist -Recurse -Force }
New-Item -ItemType Directory $dist | Out-Null

# No folder names of the building PC inside the program
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE ".cargo" }
$rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE ".rustup" }
$env:CARGO_ENCODED_RUSTFLAGS = @(
    "--remap-path-prefix=$(Get-Location)=screenlut",
    "--remap-path-prefix=$cargo=cargo",
    "--remap-path-prefix=$rustup=rustup",
    "-Ctarget-feature=+crt-static"
) -join [char]0x1f
$env:SCREENLUT_PACK = if ($Pack) { (Resolve-Path $Pack).Path } else { "" }
cargo build --release --locked
Assert-Done "The build"
Copy-Item target\release\screenlut.exe "$dist\ScreenLUT-windows-x64.exe"

$wix = $env:WIX
if (!$wix) { $wix = Join-Path ${env:ProgramFiles(x86)} "WiX Toolset v3.14" }
$wix = Join-Path $wix "bin"
if (!(Test-Path "$wix\candle.exe")) { throw "WiX Toolset 3.14 was not found" }
$work = "target\installer"
New-Item -ItemType Directory -Force $work | Out-Null
$options = @("-dVersion=$version", "-dSourceExe=target\release\screenlut.exe")
& "$wix\candle.exe" -nologo -arch x64 @options -ext WixUtilExtension -out "$work\main.wixobj" wix\main.wxs
Assert-Done "WiX candle"
# ICE91 only reminds that a per-user installer is for one user
& "$wix\light.exe" -nologo -sice:ICE91 -spdb -ext WixUIExtension -ext WixUtilExtension -out "$dist\ScreenLUT-windows-x64.msi" "$work\main.wixobj"
Assert-Done "WiX light"

# The files inside the installer are compressed, so they are checked unpacked too
$inside = Join-Path (Get-Location) "$work\inside"
if (Test-Path $inside) { Remove-Item $inside -Recurse -Force }
$unpack = Start-Process msiexec.exe "/a `"$dist\ScreenLUT-windows-x64.msi`" /qn TARGETDIR=`"$inside`"" -Wait -PassThru
if ($unpack.ExitCode -ne 0) { throw "Unpacking the installer failed" }
if ($Trial) {
    "Trial build: not checked for private names"
} else {
    $files = @("$dist\ScreenLUT-windows-x64.exe", "$dist\ScreenLUT-windows-x64.msi", $inside)
    # The pack is locked inside the program, so its texts are checked in the plain file
    $sealed = @()
    if ($Pack) {
        $files += $env:SCREENLUT_PACK
        $newest = Get-ChildItem target\release\build -Recurse -Filter filters.pack | Sort-Object LastWriteTime | Select-Object -Last 1
        $sealed = @("--sealed", $newest.FullName)
    }
    python tools\guard.py release @sealed @files
    Assert-Done "The check for private names"
    if ($Pack) {
        python tools\guard.py hidden $env:SCREENLUT_PACK "$dist\ScreenLUT-windows-x64.exe" $inside
        Assert-Done "The check that the filters are locked"
    }
}

$sums = Get-ChildItem $dist -File | Sort-Object Name | ForEach-Object {
    "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.Name)"
}
[IO.File]::WriteAllText("$dist\SHA256SUMS.txt", ($sums -join "`n") + "`n")
Get-ChildItem $dist | Select-Object Name, Length
