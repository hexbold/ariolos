# Installs a release folder made by release/pack.cjs and uses it. Run only on a fresh Actions
# desktop, in Windows PowerShell: test/packed-windows.ps1 C:\release-folder
param([Parameter(Mandatory)] [string] $Release)
$ErrorActionPreference = 'Stop'
$env:ARIOLOS_RELEASE_URL = ([Uri] $Release).AbsoluteUri
Set-Location -LiteralPath $env:RUNNER_TEMP
$install = [IO.File]::ReadAllText((Join-Path $Release 'install.ps1'))
$install | Invoke-Expression
$app = Join-Path $env:LOCALAPPDATA 'Programs\Ariolos Studio'
# Only what Windows itself and the account have on the PATH, as in a new terminal.
$env:Path = "$env:SystemRoot\System32;" + [Environment]::GetEnvironmentVariable('Path', 'User')

function Test-Exit([string] $What) { if ($LASTEXITCODE -ne 0) { throw "$What ended with $LASTEXITCODE" } }
ariolos --version; Test-Exit 'ariolos --version'
$fromBash = & "$env:ProgramFiles\Git\bin\bash.exe" -lc 'ariolos --version'; Test-Exit 'ariolos in Git Bash'
Write-Host "Git Bash: $fromBash"
ariolos new 'Test score' --template example; Test-Exit 'ariolos new'
if (!((ariolos check 'Test score' --json | Out-String | ConvertFrom-Json).engravable)) { throw 'The score cannot be drawn' }
foreach ($format in 'pdf', 'musicxml', 'midi', 'wav', 'mp3') {
    $file = ariolos export 'Test score' "--$format"; Test-Exit "export $format"
    $size = (Get-Item -LiteralPath $file).Length
    if ($size -lt 400) { throw "$file has $size bytes" }
    Write-Host "$format $size"
}
cmd.exe /d /c 'ariolos check "Missing score" >nul 2>nul'
if ($LASTEXITCODE -eq 0) { throw 'A missing score was accepted' }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
# A tooltip under the pointer is a window of its own, and Windows would report it as the main one.
$corner = [Windows.Forms.SystemInformation]::VirtualScreen
[Windows.Forms.Cursor]::Position = New-Object Drawing.Point ($corner.Right - 1), ($corner.Bottom - 1)
function Wait-StudioWindow([string] $Title) {
    for ($i = 0; $i -lt 100; $i++) {
        $windows = @(Get-Process -Name 'Ariolos Studio' -ErrorAction SilentlyContinue |
            Where-Object { $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle -like $Title })
        if ($windows.Count -eq 1) { return $windows[0] }
        Start-Sleep -Milliseconds 300
    }
    Get-Process -Name 'Ariolos Studio' -ErrorAction SilentlyContinue | Format-Table Id, MainWindowTitle | Out-Host
    throw "Timed out waiting for $Title"
}
function Close-Studio($Window) {
    if (!$Window.CloseMainWindow() -or !$Window.WaitForExit(15000)) { throw 'Studio did not close' }
    for ($i = 0; $i -lt 50 -and (Get-Process -Name 'Ariolos Studio' -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 200 }
}
ariolos studio 'Test score'; Test-Exit 'ariolos studio'
$window = Wait-StudioWindow 'Test score*Ariolos Studio'
Start-Sleep -Seconds 5
$area = [Windows.Forms.SystemInformation]::VirtualScreen
$picture = New-Object Drawing.Bitmap $area.Width, $area.Height
[Drawing.Graphics]::FromImage($picture).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
$picture.Save((Join-Path $env:ARIOLOS_TEST_PICTURES 'windows.png'))
$refused = $false
try { $install | Invoke-Expression } catch { $refused = "$_" -like '*is open*' }
if (!$refused) { throw 'An open app was not reported' }
Close-Studio $window
Start-Process -FilePath (Join-Path ([Environment]::GetFolderPath('Programs')) 'Ariolos Studio.lnk')
Close-Studio (Wait-StudioWindow '*Ariolos Studio')

$install | Invoke-Expression
& ([scriptblock]::Create($install)) -Uninstall
if (Test-Path -LiteralPath $app) { throw "$app is still there" }
if ([Environment]::GetEnvironmentVariable('Path', 'User') -like '*Ariolos*') { throw 'The PATH still names Ariolos' }
if (!(Test-Path -LiteralPath 'Test score\score.ly')) { throw 'The score is gone' }
