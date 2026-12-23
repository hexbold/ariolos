# Installs Ariolos Studio and the ariolos command on Windows, for the current user.
#
#   irm https://github.com/hexbold/ariolos/releases/latest/download/install.ps1 | iex
#   & ([scriptblock]::Create((irm https://github.com/hexbold/ariolos/releases/latest/download/install.ps1))) -Uninstall
#
# It downloads the released app, compares it with the SHA-256 checksum of the same release
# and puts it into %LOCALAPPDATA%\Programs. Run it again to update. It never asks for an
# administrator password, starts nothing and changes no security setting of Windows.
#
# Options:
#   -Dir FOLDER   put the app into FOLDER
#   -NoPath       do not add the command to the PATH of your account
#   -Uninstall    remove the app and the command; scores and settings stay
param([string] $Dir, [switch] $NoPath, [switch] $Uninstall)

# Everything runs from this function, so a download of this script that breaks off does nothing.
# It works in Windows PowerShell 5.1 and in PowerShell 7.
function Install-Ariolos([string] $Dir, [bool] $NoPath, [bool] $Uninstall) {
    $ErrorActionPreference = 'Stop'
    $name = 'Ariolos Studio'
    $tools = Join-Path $env:SystemRoot 'System32'

    function Get-AppVersion([string] $App) {
        $file = Join-Path $App 'resources\app\package.json'
        if (!(Test-Path -LiteralPath $file -PathType Leaf) -or !(Test-Path -LiteralPath (Join-Path $App "$name.exe") -PathType Leaf)) { return $null }
        try { $package = [IO.File]::ReadAllText($file) | ConvertFrom-Json } catch { return $null }
        if ($package.productName -eq $name) { return $package.version }
    }
    function Test-Running([string] $App) {
        $folder = $App.TrimEnd('\') + '\'
        foreach ($process in Get-Process) {
            $path = try { $process.Path } catch { $null }
            if ($path -and $path.StartsWith($folder, [StringComparison]::OrdinalIgnoreCase)) { return $true }
        }
        return $false
    }
    # The PATH of the account, with its %VARIABLES% as they are written there.
    function Get-UserPath {
        $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
        if (!$key) { return @() }
        try { $value = $key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) } finally { $key.Close() }
        return @("$value" -split ';' | Where-Object { $_ })
    }
    function Set-UserPath([string[]] $Folders) {
        $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
        try { $key.SetValue('Path', ($Folders -join ';'), [Microsoft.Win32.RegistryValueKind]::ExpandString) } finally { $key.Close() }
        # Setting any variable this way tells open programs that the environment has changed.
        [Environment]::SetEnvironmentVariable('ARIOLOS_INSTALLER', '1', 'User')
        [Environment]::SetEnvironmentVariable('ARIOLOS_INSTALLER', [NullString]::Value, 'User')
    }
    # Into the current folder: curl.exe and tar.exe do not understand every letter that an
    # account name, and so the path of a folder, can have.
    function Get-Download([string] $File) {
        $url = [Uri] "$base/$File"
        $proxy = @()
        if (!$url.IsFile -and !$env:HTTPS_PROXY) {
            $system = [Net.WebRequest]::GetSystemWebProxy()
            $address = if (!$system.IsBypassed($url)) { $system.GetProxy($url) }
            if ($address -and $address.Host -ne $url.Host) { $proxy = '--proxy', $address.AbsoluteUri }
        }
        & "$tools\curl.exe" -q --proto $protocols --proto-redir $protocols --fail --location --silent --show-error --connect-timeout 30 --retry 2 @proxy --output $File $url.AbsoluteUri
        if ($LASTEXITCODE -ne 0) { throw "Cannot download $base/$File" }
    }
    # A virus scanner may still be reading files that were just unpacked.
    function Move-Folder([string] $From, [string] $To) {
        for ($try = 1; ; $try++) {
            try { [IO.Directory]::Move($From, $To); return }
            catch { if ($try -ge 20) { throw }; Start-Sleep -Milliseconds 500 }
        }
    }
    # The shell opens links with any letter in their paths, WScript.Shell does not.
    function Get-Shortcut([string] $File) {
        $folder = (New-Object -ComObject Shell.Application).NameSpace((Split-Path -Parent $File))
        return $folder.ParseName((Split-Path -Leaf $File)).GetLink
    }

    if ($env:OS -ne 'Windows_NT') { throw 'This script installs the Windows app. Use install.sh on macOS and Linux.' }
    if (!$Dir) { $Dir = Join-Path $env:LOCALAPPDATA 'Programs' }
    if (![IO.Path]::IsPathRooted($Dir)) { throw '-Dir needs an absolute path.' }
    $Dir = [IO.Path]::GetFullPath($Dir)
    $app = Join-Path $Dir $name
    $bin = Join-Path $app 'resources\bin'
    $shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
    $installed = Get-AppVersion $app
    if ((Test-Path -LiteralPath $app) -and !$installed) { throw "$app is another program. Move it away or choose another folder with -Dir." }
    if ($installed -and (Test-Running $app)) { throw 'Ariolos Studio is open. Quit it and run this again.' }

    if ($Uninstall) {
        if ($installed) {
            # A rename fails as a whole while a program uses one of the files.
            $old = Join-Path $Dir ('.ariolos-install.' + [Guid]::NewGuid().ToString('N').Substring(0, 8))
            try { Move-Folder $app $old } catch { throw "A program still uses $app. Close open terminals and run this again." }
            Remove-Item -LiteralPath $old -Recurse -Force -ErrorAction SilentlyContinue
            if (Test-Path -LiteralPath $old) { Write-Host "Some files are still in use. Delete $old later." }
            Write-Host "Removed $app"
        } else { Write-Host 'Ariolos Studio is not installed.' }
        if ((Test-Path -LiteralPath $shortcut) -and (Get-Shortcut $shortcut).Path -eq (Join-Path $app "$name.exe")) {
            Remove-Item -LiteralPath $shortcut -Force
            Write-Host "Removed $shortcut"
        }
        $folders = @(Get-UserPath)
        if ($folders -contains $bin) {
            Set-UserPath @($folders | Where-Object { $_ -ne $bin })
            Write-Host 'Removed the ariolos command from your PATH'
        }
        Write-Host "Your scores are untouched. Studio's settings stay in %APPDATA%\Ariolos Studio."
        return
    }

    if (![Environment]::Is64BitOperatingSystem) { throw 'The finished app needs a 64-bit Windows.' }
    if ([Environment]::OSVersion.Version.Major -lt 10) { throw 'Ariolos Studio needs Windows 10 or later.' }
    foreach ($tool in 'curl.exe', 'tar.exe') {
        if (!(Test-Path -LiteralPath "$tools\$tool")) { throw "This Windows has no $tool. Install the current Windows updates first." }
    }
    $protocols = '=https'
    $base = 'https://github.com/hexbold/ariolos/releases/latest/download'
    # A release folder that is not on GitHub, for testing.
    if ($env:ARIOLOS_RELEASE_URL) { $base = $env:ARIOLOS_RELEASE_URL.TrimEnd('/'); $protocols = '=https,file' }

    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    # What an install left behind whose terminal was closed.
    Get-ChildItem -LiteralPath $Dir -Directory -Force -Filter '.ariolos-install.*' |
        Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-1) -and !(Test-Path -LiteralPath (Join-Path $_.FullName 'previous')) } |
        Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    # In the same folder as the app, so that the last step is a rename.
    $stage = Join-Path $Dir ('.ariolos-install.' + [Guid]::NewGuid().ToString('N').Substring(0, 8))
    New-Item -ItemType Directory -Path $stage | Out-Null
    Push-Location -LiteralPath $stage
    try {
        Get-Download 'SHA256SUMS'
        $lines = @([IO.File]::ReadAllLines("$stage\SHA256SUMS") -cmatch '^[0-9a-f]{64}  Ariolos-Studio-[0-9][0-9A-Za-z.-]*-Windows-x64\.zip$')
        if ($lines.Count -ne 1) { throw 'This release has no Windows app.' }
        $expected, $archive = $lines[0] -split '  ', 2
        $version = $archive -replace '^Ariolos-Studio-', '' -replace '-Windows-x64\.zip$', ''
        if ($installed) { Write-Host "Updating Ariolos Studio $installed to $version" }
        else { Write-Host "Downloading Ariolos Studio $version. This takes a moment." }

        Get-Download $archive
        $stream = [IO.File]::OpenRead("$stage\$archive")
        $sha = [Security.Cryptography.SHA256]::Create()
        try { $actual = [BitConverter]::ToString($sha.ComputeHash($stream)) -replace '-', '' } finally { $stream.Close(); $sha.Dispose() }
        if ($actual -ne $expected) { throw 'The download does not match its checksum. Nothing was installed. Try again.' }
        New-Item -ItemType Directory -Path "$stage\new" | Out-Null
        & "$tools\tar.exe" -xf $archive -C new
        if ($LASTEXITCODE -ne 0) { throw 'Cannot unpack the download.' }
        $found = Get-AppVersion "$stage\new\$name"
        if (!$found) { throw 'The download does not contain Ariolos Studio.' }
        if ($found -ne $version) { throw 'The app has another version than its release.' }

        if ($installed) {
            if (Test-Running $app) { throw 'Ariolos Studio was opened in the meantime. Quit it and run this again.' }
            try { Move-Folder $app "$stage\previous" } catch { throw "A program still uses $app. Close open terminals and run this again." }
        }
        Move-Folder "$stage\new\$name" $app
        Write-Host "Installed $app"
    } finally {
        Pop-Location
        # Also after Ctrl+C: the previous app goes back to its place.
        if ((Test-Path -LiteralPath "$stage\previous") -and !(Test-Path -LiteralPath $app)) { Move-Folder "$stage\previous" $app }
        Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
    }

    $target = Join-Path $app "$name.exe"
    try {
        $other = if (Test-Path -LiteralPath $shortcut) { (Get-Shortcut $shortcut).Path }
        if ($other -and $other -ne $target -and (Test-Path -LiteralPath $other)) {
            Write-Host "Kept $shortcut, which belongs to another installation."
        } else {
            # An empty link file, which the shell then fills.
            $empty = New-Object byte[] 76
            ([byte[]] (0x4C, 0, 0, 0, 1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46)).CopyTo($empty, 0)
            $empty[60] = 1
            [IO.File]::WriteAllBytes($shortcut, $empty)
            $link = Get-Shortcut $shortcut
            $link.Path = $target
            $link.WorkingDirectory = [Environment]::GetFolderPath('UserProfile')
            $link.SetIconLocation((Join-Path $app 'resources\ariolos.ico'), 0)
            $link.Save($shortcut)
            Write-Host 'Added Ariolos Studio to the Start menu'
        }
    } catch { Write-Host "Could not add Ariolos Studio to the Start menu: $_" }

    if ($NoPath) { Write-Host "Add $bin to your PATH to run ariolos from any folder." }
    else {
        $folders = @(Get-UserPath)
        if ($folders -notcontains $bin) {
            Set-UserPath ($folders + $bin)
            Write-Host 'Added the ariolos command to your PATH. Terminals that are already open need a restart.'
        }
        if (($env:Path -split ';') -notcontains $bin) { $env:Path = $env:Path.TrimEnd(';') + ';' + $bin }
        $first = Get-Command ariolos -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($first -and !$first.Source.StartsWith($bin, [StringComparison]::OrdinalIgnoreCase)) {
            Write-Host "Your terminal finds another ariolos first: $($first.Source)"
        }
    }
    Write-Host ''
    Write-Host 'Open Ariolos Studio from the Start menu, or run: ariolos studio'
}

Install-Ariolos $Dir $NoPath.IsPresent $Uninstall.IsPresent
