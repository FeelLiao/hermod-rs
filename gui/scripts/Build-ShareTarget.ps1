#Requires -Version 7.2
param(
    [Parameter(Mandatory)][ValidateSet('x64','arm64')][string]$Architecture,
    [Parameter(Mandatory)][string]$OutputDirectory
)
$ErrorActionPreference = 'Stop'
$vswhere = "${env:ProgramFiles(x86)}/Microsoft Visual Studio/Installer/vswhere.exe"
$component = if ($Architecture -eq 'arm64') { 'ARM64' } else { 'x86.x64' }
$vs = & $vswhere -latest -products '*' -requires "Microsoft.VisualStudio.Component.VC.Tools.$component" -property installationPath
if (!$vs) { throw "Install the Visual Studio MSVC tools for $Architecture." }
$hostArch = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant()
& "$vs/Common7/Tools/Launch-VsDevShell.ps1" -SkipAutomaticLocation -Arch $Architecture -HostArch $hostArch

# Use the SDK C++/WinRT headers and static runtime. Only the EXE goes into the MSIX.
& cl.exe /nologo /std:c++20 /EHsc /O2 /MT /guard:cf /DWINAPI_FAMILY=WINAPI_FAMILY_APP `
    "/Fo$OutputDirectory/HermodShare.obj" "/Fe$OutputDirectory/HermodShare.exe" `
    "$PSScriptRoot/../windows-share/ShareTarget.cpp" /link /subsystem:windows /appcontainer /guard:cf windowsapp.lib
if ($LASTEXITCODE) { throw 'Windows share target build failed.' }
