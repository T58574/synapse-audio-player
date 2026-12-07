param(
    [switch]$Test,
    [switch]$NoRelaunch
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$exePath = Join-Path $repoRoot "target\release\synapse.exe"

# 1. Gracefully stop running synapse.exe so Windows releases the file lock
$procs = Get-Process -Name "synapse" -ErrorAction SilentlyContinue
$wasRunning = $null -ne $procs -and $procs.Count -gt 0

if ($wasRunning) {
    Write-Host "[build-release] Closing running synapse.exe..."
    foreach ($p in $procs) {
        try {
            if ($p.MainWindowHandle -ne 0) {
                $null = $p.CloseMainWindow()
            }
        } catch {}
    }

    $deadline = (Get-Date).AddSeconds(2)
    while ((Get-Date) -lt $deadline) {
        if (-not (Get-Process -Name "synapse" -ErrorAction SilentlyContinue)) {
            break
        }
        Start-Sleep -Milliseconds 100
    }

    $still = Get-Process -Name "synapse" -ErrorAction SilentlyContinue
    if ($still) {
        Write-Host "[build-release] Force-stopping remaining synapse.exe..."
        $still | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 300
    }
}

Push-Location $repoRoot
try {
    if ($Test) {
        Write-Host "[build-release] Running unit tests..."
        & cargo test --bin synapse -- --test-threads=1
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }

    Write-Host "[build-release] Building release binary..."
    & cargo build --release
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

if ($wasRunning -and -not $NoRelaunch -and (Test-Path $exePath)) {
    Write-Host "[build-release] Relaunching synapse.exe..."
    Start-Process -FilePath $exePath -WorkingDirectory $repoRoot
}

Write-Host "[build-release] Done."
