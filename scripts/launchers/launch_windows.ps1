$ErrorActionPreference = "Stop"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$CoachDir = if ($env:BALATRO_COACH_DIR) {
    $env:BALATRO_COACH_DIR
} else {
    Join-Path $env:APPDATA "Balatro\BalatroCoach"
}

$LocalBin = Join-Path $ScriptDir "balatro-coach-helper.exe"
if (Test-Path $LocalBin) {
    $Bin = $LocalBin
} else {
    $Cmd = Get-Command "balatro-coach-helper.exe" -ErrorAction SilentlyContinue
    if (-not $Cmd) {
        $Cmd = Get-Command "balatro-coach-helper" -ErrorAction SilentlyContinue
    }
    if ($Cmd) {
        $Bin = $Cmd.Source
    } else {
        Write-Error "balatro-coach-helper.exe not found next to this script or in PATH."
        exit 1
    }
}

$Weights = if ($env:BALATRO_COACH_WEIGHTS) {
    $env:BALATRO_COACH_WEIGHTS
} else {
    Join-Path $ScriptDir "balatro-coach-SP320M.onnx"
}

if (-not (Test-Path $Weights)) {
    Write-Error "ONNX weights not found at: $Weights. Download balatro-coach-SP320M.onnx into $ScriptDir or set BALATRO_COACH_WEIGHTS."
    exit 1
}

& $Bin --weights $Weights --dir $CoachDir @args
exit $LASTEXITCODE
