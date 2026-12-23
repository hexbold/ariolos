# Run only on a fresh Actions desktop, after npm link.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location -LiteralPath $env:RUNNER_TEMP
Get-Command ariolos
ariolos --version
$shortcut = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'Ariolos Studio.lnk'
if (!(Test-Path -LiteralPath $shortcut -PathType Leaf)) { throw "Missing $shortcut" }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
# A tooltip under the pointer is a window of its own, and Windows would report it as the main one.
$corner = [Windows.Forms.SystemInformation]::VirtualScreen
[Windows.Forms.Cursor]::Position = New-Object Drawing.Point ($corner.Right - 1), ($corner.Bottom - 1)
function Wait-StudioWindow([string] $Title) {
    for ($i = 0; $i -lt 100; $i++) {
        $windows = @(Get-Process -Name electron -ErrorAction SilentlyContinue |
            Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle -like $Title })
        if ($windows.Count -eq 1) { return $windows[0] }
        Start-Sleep -Milliseconds 300
    }
    Get-Process -Name electron -ErrorAction SilentlyContinue | Format-Table Id, MainWindowTitle | Out-Host
    throw "Timed out waiting for $Title"
}

foreach ($entry in 'command', 'shortcut') {
    $env:ARIOLOS_STUDIO_PROFILE = Join-Path $env:RUNNER_TEMP "profile-$entry"
    $project = "Piano $entry"
    ariolos new $project --template piano
    Push-Location -LiteralPath $project
    ariolos check .
    if ($entry -eq 'command') { ariolos studio }
    else { Start-Process -FilePath $shortcut }
    $window = Wait-StudioWindow 'Ariolos Studio'
    ariolos studio .
    $score = Wait-StudioWindow "$project*Ariolos Studio"
    if ($score.Id -ne $window.Id) { throw 'Studio opened a second instance' }
    Write-Host "Opened $project in process $($score.Id) via $entry"
    if (!$score.CloseMainWindow() -or !$score.WaitForExit(15000)) { throw 'Studio did not close' }
    Pop-Location
}
