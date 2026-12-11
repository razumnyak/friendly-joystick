param([switch]$Small, [switch]$SkipChecks, [string]$HidMaestroSdk = '')
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Set-Location (Join-Path $PSScriptRoot '..')
foreach ($tool in @('cargo','cmake','dotnet')) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "Missing build tool: $tool" }
}
$target = 'x86_64-pc-windows-msvc'
$profile = if ($Small) { 'release-small' } else { 'release' }
$version = '2.3.0'
$expectedSdkHash = '9a2e32ccc4cc186098c47073e10396003b6a12dbd479acc351d9576f568135a8'
# Obtain only the pinned official SDK. Never run the downloaded executables or install drivers during build.
if (-not $HidMaestroSdk) {
    $vendor = Join-Path (Get-Location) "target/vendor/hidmaestro-$version"
    New-Item -ItemType Directory -Force $vendor | Out-Null
    $sdkFiles = @(Get-ChildItem $vendor -Recurse -Filter HIDMaestro.Core.dll -File)
    if ($sdkFiles.Count -eq 0) {
        $zip = Join-Path $vendor 'release.zip'
        Invoke-WebRequest "https://github.com/hifihedgehog/HIDMaestro/releases/download/v$version/HIDMaestro-v$version.zip" -OutFile $zip
        Expand-Archive $zip (Join-Path $vendor 'sdk') -Force
        $sdkFiles = @(Get-ChildItem (Join-Path $vendor 'sdk') -Recurse -Filter HIDMaestro.Core.dll -File)
    }
    # The release can include SDK copies beside test tools. Prefer the shallowest file.
    if ($sdkFiles.Count -eq 0) { throw 'SDK assembly missing in release ZIP.' }
    $HidMaestroSdk = ($sdkFiles | Sort-Object { $_.FullName.Length } | Select-Object -First 1).FullName
}
$HidMaestroSdk = (Resolve-Path $HidMaestroSdk).Path
if ((Get-FileHash $HidMaestroSdk -Algorithm SHA256).Hash.ToLowerInvariant() -ne $expectedSdkHash) {
    throw "HIDMaestro SDK SHA-256 mismatch; expected official $version SDK. Review release and update pin explicitly."
}
$licenseDir = Split-Path $HidMaestroSdk -Parent
foreach ($notice in @('LICENSE','THIRD-PARTY-NOTICES.txt')) {
    if (-not (Test-Path (Join-Path $licenseDir $notice))) { throw "Missing $notice beside the official SDK DLL." }
}
function Run-Cargo { & cargo @args; if ($LASTEXITCODE -ne 0) { throw "Cargo failed: $LASTEXITCODE" } }
& rustup target add $target
if ($LASTEXITCODE -ne 0) { throw 'Cannot install Windows MSVC target.' }
if (-not (Test-Path Cargo.lock)) { Run-Cargo generate-lockfile }
if (-not $SkipChecks) { Run-Cargo test --locked -p joy-core }
$bridgeDir = Join-Path (Get-Location) 'target/hidmaestro-bridge'
$aotPreference = if ($Small) { "Size" } else { "Speed" }
& dotnet publish native/hidmaestro-bridge/PortableJoy.HidMaestro.csproj -c Release -r win-x64 -p:PublishAot=true "-p:OptimizationPreference=$aotPreference" "-p:HidMaestroSdk=$HidMaestroSdk" -o $bridgeDir
if ($LASTEXITCODE -ne 0) { throw 'HIDMaestro NativeAOT bridge publish failed.' }
$env:PJ_EMBED_BRIDGE = Join-Path $bridgeDir 'portable_joy_hidmaestro.dll'
try { Run-Cargo build --locked -p portable-joy --target $target --profile $profile } finally { Remove-Item Env:PJ_EMBED_BRIDGE -ErrorAction SilentlyContinue }
New-Item -ItemType Directory -Force dist | Out-Null
# Remove obsolete sidecar if building over an older output directory.
Remove-Item dist/portable_joy_hidmaestro.dll -ErrorAction SilentlyContinue
Copy-Item "target/$target/$profile/portable_joy.exe" dist/portable_joy.exe -Force
Copy-Item (Join-Path $licenseDir 'LICENSE') dist/LICENSE-HIDMaestro.txt -Force
Copy-Item (Join-Path $licenseDir 'THIRD-PARTY-NOTICES.txt') dist/THIRD-PARTY-NOTICES-HIDMaestro.txt -Force
Copy-Item README.md dist/README.md -Force
# Verify DLL exports/load without creating a controller or touching driver setup.
if (-not $SkipChecks) {
    $check = Start-Process -FilePath (Join-Path (Get-Location) 'dist/portable_joy.exe') -ArgumentList '--check-bridge' -PassThru
    if (-not $check.WaitForExit(30000)) { $check.Kill(); $check.WaitForExit(); throw 'Bridge load check timed out.' }
    if ($check.ExitCode -ne 0) { throw "Embedded NativeAOT bridge load check failed: $($check.ExitCode)" }
}
Get-FileHash dist/portable_joy.exe -Algorithm SHA256 | Format-List
$size = [ordered]@{ profile = $profile; target = $target; executable_bytes = (Get-Item dist/portable_joy.exe).Length; bridge_bytes = (Get-Item (Join-Path $bridgeDir "portable_joy_hidmaestro.dll")).Length }
$size | ConvertTo-Json | Set-Content -Encoding utf8 dist/build-size.json
$size | Format-Table
Write-Host 'Output: dist/portable_joy.exe (embedded bridge; driver must be installed separately)' 
