#Requires -Version 7.2
[CmdletBinding()]
param(
    [ValidateSet('x64','arm64')][string]$Architecture = 'x64',
    [switch]$Preview,
    [uint16]$PreviewRevision = 0,
    [switch]$SkipBuild
)
$ErrorActionPreference = 'Stop'
$gui = Split-Path $PSScriptRoot
$root = Split-Path $gui
$conf = Get-Content -Raw -LiteralPath "$gui/src-tauri/tauri.conf.json" | ConvertFrom-Json
if (!$IsWindows) { throw 'Run on Windows with the Windows SDK installed.' }
$Name = 'FeelLiao.HermodTransfer'
$Publisher = 'CN=37A01BFF-1DAB-45E5-9B67-AA76C0655A7C'
$PublisherDisplayName = 'FeelLiao'
$DisplayName = 'HermodTransfer'
if ($Preview) {
    $Name = 'Hermod.LocalPreview'
    $Publisher = 'CN=Hermod.LocalPreview'
    $PublisherDisplayName = 'Hermod Preview'
    $DisplayName = 'Hermod Preview'
}
$appVersion = [version]$conf.version
$Version = "$($appVersion.Major + 1).$($appVersion.Minor).$($appVersion.Build).0"
if ($Version -notmatch '^\d{1,5}\.\d{1,5}\.\d{1,5}\.0$' -or ([version]$Version).Major -lt 1 -or
    ($Version.Split('.') | Where-Object { [int]$_ -gt 65535 })) {
    throw 'Use an increasing Store version Major.Minor.Build.0, Major >= 1; each field <= 65535.'
}
if ($Preview) { $Version = $Version -replace '\.0$', ".$PreviewRevision" }
elseif ($PreviewRevision) { throw 'Revision is reserved for local previews only.' }
$bin = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
$tool = Get-ChildItem "$bin/10.*/x64/makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
if (!$tool) { throw 'MakeAppx.exe not found. Install the Windows 10/11 SDK.' }
if (!$SkipBuild) {
    Push-Location $gui
    try {
        & node node_modules/@tauri-apps/cli/tauri.js build --no-bundle -- --locked
        if ($LASTEXITCODE) { throw 'Tauri release build failed.' }
    } finally { Pop-Location }
}
$target = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR, $gui) } else { "$gui/src-tauri/target" }
$exe = Join-Path $target 'release/hermod-gui.exe'
$share = Join-Path $target 'release/HermodShare.exe'
if (!$SkipBuild -or !(Test-Path -LiteralPath $share)) {
    # Isolate the MSVC developer environment from subsequent packaging steps.
    & pwsh -NoProfile -NonInteractive -File "$PSScriptRoot/Build-ShareTarget.ps1" `
        -Architecture $Architecture -OutputDirectory (Split-Path $share)
    if ($LASTEXITCODE) { throw 'Could not build the Windows share target.' }
}
$pe = [IO.BinaryReader]::new([IO.File]::OpenRead($exe))
try {
    $pe.BaseStream.Position = 60
    $pe.BaseStream.Position = $pe.ReadInt32()
    $machine = @{x64=0x8664; arm64=0xAA64}[$Architecture]
    if ($pe.ReadUInt32() -ne 0x4550 -or $pe.ReadUInt16() -ne $machine) { throw "Expected $Architecture PE." }
} finally { $pe.Dispose() }
$out = Join-Path $root 'store-output'
$stage = Join-Path $out ([guid]::NewGuid().ToString('N'))
$package = Join-Path $out "hermod-windows-$Architecture.msix"
if ($Preview) { $package = Join-Path $out "$Name`_$Version`_$Architecture.msix" }
New-Item -ItemType Directory -Path "$stage/Assets" -Force | Out-Null
try {
    Copy-Item -LiteralPath $exe -Destination "$stage/HermodTransfer.exe"
    Copy-Item -LiteralPath $share -Destination "$stage/HermodShare.exe"
    foreach ($asset in 'StoreLogo','Square44x44Logo','Square150x150Logo') {
        Copy-Item -LiteralPath "$gui/src-tauri/icons/$asset.png" -Destination "$stage/Assets"
    }
    [xml]$manifest = @'
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
         xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
         xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10"
         IgnorableNamespaces="uap uap10">
  <Identity ProcessorArchitecture="x64" />
  <Properties>
    <DisplayName>Hermod</DisplayName>
    <PublisherDisplayName>Hermod</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources><Resource Language="en-US"/><Resource Language="zh-CN"/></Resources>
  <Applications>
    <Application Id="Hermod" Executable="HermodTransfer.exe" uap10:RuntimeBehavior="packagedClassicApp" uap10:TrustLevel="appContainer">
      <uap:VisualElements DisplayName="Hermod" Description="Encrypted peer-to-peer file transfer"
        Square44x44Logo="Assets\Square44x44Logo.png" Square150x150Logo="Assets\Square150x150Logo.png" BackgroundColor="transparent" />
      <Extensions>
        <uap:Extension Category="windows.shareTarget" EntryPoint="Hermod.Share" Executable="HermodShare.exe"
                       uap10:RuntimeBehavior="windowsApp" uap10:TrustLevel="appContainer">
          <uap:ShareTarget>
            <uap:SupportedFileTypes><uap:SupportsAnyFileType /></uap:SupportedFileTypes>
          </uap:ShareTarget>
        </uap:Extension>
      </Extensions>
    </Application>
  </Applications>
  <Capabilities><Capability Name="internetClientServer"/><Capability Name="privateNetworkClientServer"/></Capabilities>
</Package>
'@
    $manifest.Package.Identity.SetAttribute('Name', $Name)
    $manifest.Package.Identity.SetAttribute('ProcessorArchitecture', $Architecture)
    $manifest.Package.Identity.SetAttribute('Publisher', $Publisher)
    $manifest.Package.Identity.SetAttribute('Version', $Version)
    $manifest.Package.Properties.DisplayName = $DisplayName
    $manifest.Package.Properties.PublisherDisplayName = $PublisherDisplayName
    $manifest.Package.Applications.Application.VisualElements.SetAttribute('DisplayName', $DisplayName)
    $manifest.Save("$stage/AppxManifest.xml")
    & $tool.FullName pack /o /d $stage /p $package
    if ($LASTEXITCODE) { throw 'MakeAppx validation or packaging failed.' }
    & $tool.FullName unpack /o /p $package /d "$stage/verification"
    if ($LASTEXITCODE -or (Get-FileHash $exe).Hash -ne (Get-FileHash "$stage/verification/HermodTransfer.exe").Hash -or
        (Get-FileHash $share).Hash -ne (Get-FileHash "$stage/verification/HermodShare.exe").Hash) {
        throw 'MSIX extraction or executable verification failed.'
    }
    Write-Host "Unsigned $Architecture MSIX: $package"
} finally {
    $resolved = (Resolve-Path -LiteralPath $stage).Path
    if ((Split-Path $resolved) -eq $out -and (Split-Path $resolved -Leaf) -match '^[a-f0-9]{32}$') {
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
