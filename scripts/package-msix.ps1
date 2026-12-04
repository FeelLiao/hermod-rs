param(
    [Parameter(Mandatory)][ValidateSet('x64','arm64')][string]$Architecture,
    [string]$OutputDirectory = 'dist/windows'
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path "$PSScriptRoot/..").Path
$target = if ($Architecture -eq 'arm64') { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }

Push-Location $root
try {
    node node_modules/vue-tsc/bin/vue-tsc.js --noEmit
    if ($LASTEXITCODE -ne 0) { throw 'Frontend typecheck failed' }
    node node_modules/vite/bin/vite.js build
    if ($LASTEXITCODE -ne 0) { throw 'Frontend Vite build failed' }
    cargo build --locked --release --target $target -p hermod-transfer
    if ($LASTEXITCODE -ne 0) { throw "Cargo release build failed for $target" }
} finally {
    Pop-Location
}

$exe = "$root/target/$target/release/hermod-transfer.exe"
if (-not (Test-Path $exe)) { throw "Tauri executable not found: $exe" }

$version = (Get-Content "$root/Cargo.toml" | Select-String '^version = "([0-9]+)\.([0-9]+)\.([0-9]+)"' | Select-Object -First 1).Matches[0].Groups
$storeVersion = "$([int]$version[1].Value + 1).$($version[2].Value).$($version[3].Value).0"
$kit = Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/bin" -Directory |
    Where-Object { (Test-Path "$($_.FullName)/x64/makeappx.exe") -and (Test-Path "$($_.FullName)/x64/makepri.exe") } |
    Sort-Object { [version]$_.Name } -Descending |
    Select-Object -First 1
if (-not $kit) { throw 'Windows SDK MakeAppx and MakePRI are required' }

$output = New-Item -ItemType Directory -Force $OutputDirectory
$work = "$root/target/msix-$Architecture-$([guid]::NewGuid().ToString('N'))"
$stage = New-Item -ItemType Directory -Force "$work/payload"

Copy-Item $exe "$stage/HermodTransfer.exe"
Copy-Item "$root/packaging/windows/Assets" $stage -Recurse
Copy-Item "$root/packaging/windows/Strings" $stage -Recurse

[xml]$manifest = Get-Content "$root/packaging/windows/AppxManifest.xml" -Raw
$manifest.Package.Identity.SetAttribute('Version', $storeVersion)
$manifest.Package.Identity.SetAttribute('ProcessorArchitecture', $Architecture)
$manifest.Save("$stage/AppxManifest.xml")

& "$($kit.FullName)/x64/makepri.exe" createconfig /cf "$work/priconfig.xml" /dq en-US /o
if ($LASTEXITCODE -ne 0) { throw 'MakePRI configuration failed' }
[xml]$pri = Get-Content "$work/priconfig.xml" -Raw
foreach ($node in @($pri.SelectNodes('//packaging'))) { $node.ParentNode.RemoveChild($node) | Out-Null }
$pri.Save("$work/priconfig.xml")
& "$($kit.FullName)/x64/makepri.exe" new /pr $stage /cf "$work/priconfig.xml" /mn "$stage/AppxManifest.xml" /of "$stage/resources.pri" /o
if ($LASTEXITCODE -ne 0) { throw 'MakePRI failed' }

$msix = Join-Path $output.FullName "hermod-windows-$Architecture.msix"
& "$($kit.FullName)/x64/makeappx.exe" pack /d $stage /p $msix /l /o
if ($LASTEXITCODE -ne 0) { throw 'MakeAppx failed' }

$python = Get-Command python -ErrorAction SilentlyContinue
if ($python) {
    & $python.Source --version *> $null
}
if ($python -and $LASTEXITCODE -eq 0) {
    & $python.Source "$PSScriptRoot/verify-msix.py" $msix $Architecture
    if ($LASTEXITCODE -ne 0) { throw 'Microsoft Store MSIX validation failed' }
} else {
    Write-Warning 'Python was not found; CI will run the mandatory Store package verifier.'
}
Write-Output $msix
