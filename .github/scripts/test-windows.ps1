# Exercise the actual GUI without a game, an account or a network connection.
param([Parameter(Mandatory)][string] $Executable)

$ErrorActionPreference = 'Stop'
$root = (New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ([guid]::NewGuid()))).FullName
$env:APPDATA = (New-Item -ItemType Directory "$root/Roaming").FullName
$env:LOCALAPPDATA = (New-Item -ItemType Directory "$root/Local").FullName
$settings = New-Item -ItemType Directory "$env:APPDATA/ffxiv-native-launcher"

foreach ($screen in 'Setup', 'Home') {
    if ($screen -eq 'Home') {
        "edition = 'Windows'" | Set-Content "$settings/config.toml" -Encoding utf8NoBOM
    }
    $log = "$root/$screen.log"
    $app = Start-Process -FilePath $Executable -ArgumentList '--offline' -PassThru -RedirectStandardError $log
    try {
        $deadline = [DateTime]::UtcNow.AddSeconds(30)
        do {
            Start-Sleep -Milliseconds 250
            $app.Refresh()
            if ($app.HasExited) { throw "Aethergate exited during $screen startup ($($app.ExitCode))" }
        } until ($app.MainWindowHandle -ne 0 -or [DateTime]::UtcNow -gt $deadline)
        # Let GPUI draw the first frame and complete its initial background work.
        Start-Sleep -Seconds 3
        $app.Refresh()
        if ($app.HasExited -or $app.MainWindowTitle -notlike 'Aethergate*' -or !$app.Responding) {
            throw "No responsive Aethergate window on $screen"
        }
        Write-Host "$screen opened and responded ($($app.MainWindowTitle))"
        if (!$app.CloseMainWindow() -or !$app.WaitForExit(10000) -or $app.ExitCode -ne 0) {
            throw "Aethergate did not close cleanly from $screen"
        }
    } finally {
        if (!$app.HasExited) { $app.Kill() }
        Get-Content $log
        $app.Dispose()
    }
}
