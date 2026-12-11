param([string]$Exe = 'dist/portable_joy.exe')
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$psi = [System.Diagnostics.ProcessStartInfo]::new()
$psi.FileName = (Resolve-Path $Exe).Path
$psi.ArgumentList.Add('--worker')
$psi.UseShellExecute = $false
$psi.RedirectStandardInput = $true
$psi.RedirectStandardOutput = $true
$psi.RedirectStandardError = $true
$p = [System.Diagnostics.Process]::Start($psi)
try {
    # No Start command: this test must not create virtual hardware or require a driver.
    $p.StandardInput.WriteLine('{"id":1,"command":{"Mode":"P1"}}')
    $p.StandardInput.Flush()
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    $ack = $false
    while ([DateTime]::UtcNow -lt $deadline) {
        $line = $p.StandardOutput.ReadLineAsync()
        if (-not $line.Wait(2000)) { throw 'No IPC snapshot from worker.' }
        if ($null -eq $line.Result) { throw 'Worker pipe closed unexpectedly.' }
        $event = $line.Result | ConvertFrom-Json
        if ($event.PSObject.Properties['Fatal']) { throw "Worker fatal: $($event.Fatal)" }
        if ($event.PSObject.Properties['Snapshot'] -and $event.Snapshot.applied_request -eq 1) {
            if ($event.Snapshot.mode -ne 'P1' -or $event.Snapshot.active) { throw 'Invalid disabled-worker state.' }
            $ack = $true; break
        }
    }
    if (-not $ack) { throw 'Mode command acknowledgement missing.' }
    $p.StandardInput.WriteLine('{"id":2,"command":"Shutdown"}')
    $p.StandardInput.Flush()
    $p.StandardInput.Close()
    if (-not $p.WaitForExit(5000)) { throw 'Worker did not exit after Shutdown.' }
    if ($p.ExitCode -ne 0) { throw "Worker exit code: $($p.ExitCode)" }
    Write-Host 'IPC smoke test passed (no driver or physical controllers required).'
} finally {
    if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
    $p.Dispose()
}
