# Elevated: build the installer, then kill + silent install. Not elevated: start the app.
# Run through rebuild_restart.cmd. REBUILD_TEST (tests only): no UAC, no pause.
param([switch]$Elevated)

$root = Split-Path -Parent $PSScriptRoot
$test = $env:REBUILD_TEST
$app = "$env:LOCALAPPDATA\Programs\RustCord\rustcord.exe"
if ($test) { $app = $env:REBUILD_TEST_APP }

function Fail($what, $code) {
    Write-Host "$what failed, exit $code" -ForegroundColor Red
    if (-not $test) { $null = Read-Host 'Press Enter to close' }
    exit $code
}

function Step($n, $name, [scriptblock]$command) {
    Write-Host "step ${n}: $name"
    $global:LASTEXITCODE = 1  # stays 1 if the command is not found
    & $command
    if ($LASTEXITCODE -ne 0) { Fail "step ${n}: $name" $LASTEXITCODE }
}

function Invoke-Steps {
    Step 1 'build' { & "$root\build-installer.cmd" }
    Step 2 'install' { python "$root\scripts\install.py" --no-launch }
}

if ($Elevated) { Invoke-Steps; exit 0 }

Write-Host "rebuild and restart (PowerShell $($PSVersionTable.PSVersion.Major))"
$admin = -not $test -and ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
# Tells the wrapper the steps were reached: do not rerun them under powershell.
if ($env:REBUILD_MARK) { Set-Content -LiteralPath $env:REBUILD_MARK -Value 1 }

if ($admin) {
    Invoke-Steps
} else {
    $start = @{
        FilePath = (Get-Process -Id $PID).Path
        ArgumentList = '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"", '-Elevated'
        PassThru = $true
        ErrorAction = 'Stop'
    }
    if ($test) { $start.NoNewWindow = $true } else { $start.Verb = 'RunAs' }
    try {
        if ($test -eq 'declined') { throw 'declined' }
        $child = Start-Process @start
    } catch {
        Write-Host "elevation failed: $($_.Exception.Message)"
        Fail 'elevation' 1223
    }
    # Holding the handle keeps ExitCode readable in PowerShell 5.
    $null = $child.Handle
    # Not Start-Process -Wait: that also waits for build helpers such as mspdbsrv.exe.
    $child.WaitForExit()
    # The elevated window has already shown the error and waited.
    if ($child.ExitCode -ne 0) { exit $child.ExitCode }
}

Write-Host "step 3: start $app"
try {
    # explorer.exe starts the app without our elevation.
    if ($admin) { Start-Process explorer.exe "`"$app`"" -ErrorAction Stop }
    else { Start-Process $app -ErrorAction Stop }
} catch {
    Write-Host $_.Exception.Message
    Fail 'step 3: start' 1
}
exit 0
