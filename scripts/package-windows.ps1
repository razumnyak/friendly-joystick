param([string]$Version = '0.9.5')
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Set-Location (Join-Path $PSScriptRoot '..')
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid release version.' }
$files = @('dist/portable_joy.exe','dist/LICENSE-HIDMaestro.txt','dist/THIRD-PARTY-NOTICES-HIDMaestro.txt','dist/README.md','dist/build-size.json')
foreach ($file in $files) { if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing $file. Run build-windows.ps1 first." } }
$zip = "dist/portable-joy-$Version-windows-x64.zip"
if ((Test-Path -LiteralPath $zip) -or (Test-Path -LiteralPath "$zip.sha256")) { throw "Output or checksum exists: $zip. Move both before packaging." }
$probe = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $probe | Out-Null
try {
    $exe = (Resolve-Path 'dist/portable_joy.exe').Path
    $report = Join-Path $probe 'version.json'
    $process = Start-Process -FilePath $exe -ArgumentList @('--version-report', ('"' + $report + '"')) -PassThru
    if (-not $process.WaitForExit(10000)) { $process.Kill(); $process.WaitForExit(); throw 'Version probe timed out.' }
    if ($process.ExitCode -ne 0) { throw 'Version probe failed.' }
    $metadata = Get-Content -LiteralPath $report -Raw | ConvertFrom-Json
    if ($metadata.version -ne $Version -or $metadata.os -ne 'windows' -or $metadata.arch -ne 'x86_64') { throw 'Executable version or target mismatch.' }
} finally { Remove-Item -LiteralPath $probe -Recurse -Force }
Compress-Archive -LiteralPath $files -DestinationPath $zip -CompressionLevel Optimal
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
$exeHash = (Get-FileHash -LiteralPath 'dist/portable_joy.exe' -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $([IO.Path]::GetFileName($zip))" | Set-Content -LiteralPath "$zip.sha256" -Encoding ascii
"$exeHash  portable_joy.exe" | Set-Content -LiteralPath 'dist/portable_joy.exe.sha256' -Encoding ascii
Write-Host "Package: $zip (driver not included; executable signing is separate)"
