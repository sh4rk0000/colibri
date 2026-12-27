# Installs Colibri, or updates it, on Windows. In PowerShell:
#   irm https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.ps1 | iex
# To remove everything, type `coli uninstall`: it shows the line to use.
#
# It all goes in .colibri in your own folder, which is added to your Path. A new version is unpacked
# and tried next to the old one, then takes its place: a problem before leaves the old one.
# Everything is inside { } and starts on the last line, so half a script does nothing.
param([string] $What = 'install')

$colibri = {
    param([string] $What)
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # with it, old versions of PowerShell are very slow

    # the text of an error for the user; no `exit`: it would close the window
    function Stop-Here([string] $Text) { throw $Text }

    $github = 'https://github.com/sh4rk0000/colibri/releases/latest/download'
    $from = if ($env:COLIBRI_DOWNLOAD) { $env:COLIBRI_DOWNLOAD } else { $github } # for the tests of Colibri itself
    $base = Join-Path $env:USERPROFILE '.colibri'
    $app = Join-Path $base 'app'
    $old = Join-Path $base 'app-old'
    $new = Join-Path $base 'app-new'

    function Remove-Folder([string] $Path) {
        if (Test-Path -LiteralPath $Path) { Remove-Item -LiteralPath $Path -Recurse -Force }
    }

    # The Path of the user, with its %NAMES% as they are
    function Edit-Path([bool] $Add) {
        $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
        try {
            $path = [string] $key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
            $kind = if ($key.GetValueNames() -contains 'Path') { $key.GetValueKind('Path') } else { 'ExpandString' }
            $there = ($path -split ';') -contains $app
            if ($there -eq $Add) { return $false }
            $parts = @($path -split ';' | Where-Object { $_ -and $_ -ne $app })
            if ($Add) { $parts += $app }
            $key.SetValue('Path', ($parts -join ';'), $kind)
        } finally { $key.Close() }
        # tells Windows that something changed, for the next terminals
        [Environment]::SetEnvironmentVariable('COLIBRI_NEWS', $null, 'User')
        return $true
    }

    function Get-File([string] $Name) {
        $to = Join-Path $new $Name
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$from/$Name" -OutFile $to
        } catch {
            $answer = $_.Exception.PSObject.Properties['Response']
            if ($answer -and $answer.Value -and [int] $answer.Value.StatusCode -eq 404) {
                Stop-Here "the newest version of Colibri has no file $Name.`nIt may be on its way: try again in half an hour. If it stays so: https://github.com/sh4rk0000/colibri/issues"
            }
            Stop-Here "the download stopped: $($_.Exception.Message)`nIs this computer online, and is there room on the disk (600 MB)? Try again: nothing was changed."
        }
    }

    function Install-Colibri {
        # an install that was cut at the worst moment
        if (-not (Test-Path -LiteralPath $app) -and (Test-Path -LiteralPath $old)) { [IO.Directory]::Move($old, $app) }
        Remove-Folder $new
        New-Item -ItemType Directory -Force -Path $new | Out-Null

        Get-File 'SHA256SUMS'
        $file = 'colibri-windows.zip'
        $want = ''
        foreach ($l in Get-Content -LiteralPath (Join-Path $new 'SHA256SUMS')) {
            if ($l -match '^([0-9a-f]{64}) [ *](.+)$' -and $Matches[2] -eq $file) { $want = $Matches[1] }
        }
        if (-not $want) { Stop-Here 'the newest version of Colibri has no download for Windows.' }
        $exe = Join-Path $app 'coli.exe'
        $mark = Join-Path $app 'installed.txt' # the sum of the version that is here
        if ((Test-Path -LiteralPath $exe) -and (Test-Path -LiteralPath $mark) -and (Get-Content -LiteralPath $mark -TotalCount 1) -eq $want) {
            Write-Host "$(& $exe version) is already the newest version."
            return
        }

        Write-Host 'Getting Colibri (about 100 MB)...'
        Get-File $file
        $zip = Join-Path $new $file
        if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $want) {
            Stop-Here "the download is damaged: its SHA-256 sum is not the right one.`nTry again: nothing was changed."
        }
        Write-Host 'Unpacking...'
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        try {
            [IO.Compression.ZipFile]::ExtractToDirectory($zip, $new)
        } catch {
            Stop-Here "can't unpack the download: $($_.Exception.Message)`nIs the disk full? Colibri needs about 600 MB."
        }
        $ready = Join-Path $new 'colibri'
        $version = try { & (Join-Path $ready 'coli.exe') version } catch { '' }
        if ("$version" -notlike 'colibri *') { Stop-Here "Colibri doesn't start on this computer. Maybe an antivirus stops it." }
        Set-Content -LiteralPath (Join-Path $ready 'installed.txt') -Value $want -Encoding ASCII

        Remove-Folder $old
        if (Test-Path -LiteralPath $app) {
            try { [IO.Directory]::Move($app, $old) } catch {
                Stop-Here "Colibri is being used.`nClose the programs that you started with it (and the terminals in its folder), then try again."
            }
        }
        try { [IO.Directory]::Move($ready, $app) } catch {
            if (Test-Path -LiteralPath $old) { [IO.Directory]::Move($old, $app) }
            Stop-Here "can't write in ${base}: $($_.Exception.Message)"
        }
        try { Remove-Folder $old } catch { } # the next time
        Write-Host "`n$version is ready, in $app"
    }

    function Uninstall-Colibri {
        if (-not (Test-Path -LiteralPath $base)) { Stop-Here "there is no Colibri in $base." }
        Remove-Folder $old
        if (Test-Path -LiteralPath $app) {
            try { [IO.Directory]::Move($app, $old) } catch {
                Stop-Here "Colibri is being used.`nClose the programs that you started with it (and the terminals in its folder), then try again."
            }
        }
        Remove-Folder $old
        Remove-Folder $new
        if (-not (Get-ChildItem -LiteralPath $base -Force)) { Remove-Folder $base }
        Remove-Folder (Join-Path $env:LOCALAPPDATA 'colibri') # what `coli` keeps to go faster
        Edit-Path $false | Out-Null
        Write-Host 'Colibri is removed. Goodbye!'
    }

    try {
        if ($env:OS -ne 'Windows_NT') {
            Stop-Here "this one is for Windows. On Mac and Linux, type this:`n  curl -fsSL https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.sh | sh"
        }
        if (-not [Environment]::Is64BitOperatingSystem) { Stop-Here 'Colibri needs a 64-bit Windows.' }
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        if ($What -eq 'uninstall') {
            Uninstall-Colibri
            return
        }
        try { Install-Colibri } finally { try { Remove-Folder $new } catch { } }
        if (Edit-Path $true) { Write-Host 'Its folder was added to your Path, so that new terminals know `coli`.' }
        if (($env:Path -split ';') -notcontains $app) { $env:Path += ";$app" }
        Write-Host "`nMake your first program:`n  coli new hello`n`nOr play:`n  coli run `"$(Join-Path $app 'examples\guess.coli')`"`n`nLater: coli update, coli uninstall"
    } catch {
        Write-Host "`nError: $($_.Exception.Message)" -ForegroundColor Red
    }
}
& $colibri $What
