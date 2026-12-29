# Installs Kyro for the current user:
#   irm https://github.com/externref/kyro/releases/latest/download/install.ps1 | iex
param(
    # the version to download instead of the latest one, such as 2.0.0
    [string]$Version = $env:KYRO_VERSION,
    # an archive that is already on this computer
    [string]$Archive,
    # build this repository with Rust instead of downloading Kyro
    [switch]$Source,
    # where to install Kyro
    [string]$Directory = (Join-Path $HOME ".kyro"),
    # leave PATH and KYRO_HOME alone
    [switch]$NoPath
)

function Get-KyroArchive([string]$Version, [string]$Folder) {
    if (-not [Environment]::Is64BitOperatingSystem) {
        throw "Kyro needs a 64-bit version of Windows."
    }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $name = "kyro-windows-x64.zip"
    $releases = "https://github.com/externref/kyro/releases"
    $url = "$releases/latest/download"
    if ($Version) {
        $url = "$releases/download/v$($Version.TrimStart('v'))"
    }

    Write-Host "downloading $url/$name..."
    $archive = Join-Path $Folder $name
    $sums = Join-Path $Folder "SHA256SUMS"
    try {
        Invoke-WebRequest -UseBasicParsing -Uri "$url/$name" -OutFile $archive
        Invoke-WebRequest -UseBasicParsing -Uri "$url/SHA256SUMS" -OutFile $sums
    } catch {
        throw "The download failed: $($_.Exception.Message) See $releases for the available versions."
    }

    $line = Get-Content $sums | Where-Object { $_ -match "\s\*?$([regex]::Escape($name))$" } | Select-Object -First 1
    $expected = "$line".Split(" ")[0]
    if (-not $expected -or (Get-FileHash $archive -Algorithm SHA256).Hash -ne $expected) {
        throw "The downloaded file is damaged, because its checksum is wrong. Try again."
    }
    return $archive
}

function Set-KyroEnvironment([string]$Directory) {
    # reads and writes the registry directly to keep variables such as %USERPROFILE% in PATH
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey("Environment")
    try {
        $path = [string]$key.GetValue("Path", "", "DoNotExpandEnvironmentNames")
        $entries = @($path.Split(";") | Where-Object { $_ })
        $expanded = $entries | ForEach-Object { [Environment]::ExpandEnvironmentVariables($_).TrimEnd("\") }
        if ($expanded -notcontains $Directory) {
            $key.SetValue("Path", (($entries + $Directory) -join ";"), "ExpandString")
        }
    } finally {
        $key.Close()
    }
    # this also tells other programs that the variables have changed
    [Environment]::SetEnvironmentVariable("KYRO_HOME", $Directory, "User")

    $env:KYRO_HOME = $Directory
    if ($env:Path.Split(";") -notcontains $Directory) {
        $env:Path += ";$Directory"
    }
}

function Install-Kyro {
    $ErrorActionPreference = "Stop"
    # the progress bar makes downloads many times slower
    $ProgressPreference = "SilentlyContinue"
    $target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Directory).TrimEnd("\")
    $temporary = Join-Path ([IO.Path]::GetTempPath()) "kyro-$([Guid]::NewGuid())"
    $null = New-Item -ItemType Directory -Path $temporary

    try {
        if ($Source) {
            Write-Host "building the kyro binary in release mode..."
            Push-Location $PSScriptRoot
            try {
                cargo build --release
                if ($LASTEXITCODE -ne 0) { throw "The build failed." }
            } finally {
                Pop-Location
            }
            $binary = Join-Path $PSScriptRoot "target\release\kyro.exe"
            $library = Join-Path $PSScriptRoot "lib"
        } else {
            $file = $Archive
            if (-not $file) { $file = Get-KyroArchive $Version $temporary }
            Expand-Archive -Path $file -DestinationPath $temporary
            $folder = Join-Path $temporary "kyro-windows-x64"
            $binary = Join-Path $folder "kyro.exe"
            $library = Join-Path $folder "lib"
        }

        # nothing is replaced if the new version doesn't work on this computer
        $null = & $binary --version
        if ($LASTEXITCODE -ne 0) { throw "This version of Kyro doesn't run on this computer." }

        Write-Host "installing kyro in $target..."
        $null = New-Item -ItemType Directory -Force -Path (Join-Path $target "lib")
        Remove-Item -Path (Join-Path $target "kyro-old-*.exe") -Force -ErrorAction SilentlyContinue
        $installed = Join-Path $target "kyro.exe"
        if (Test-Path $installed) {
            # editors may be running this file as a language server, which allows renaming it but not replacing it
            Rename-Item -Path $installed -NewName "kyro-old-$(Get-Random).exe"
        }
        Copy-Item -Path $binary -Destination $installed
        Remove-Item -Path (Join-Path $target "lib\http.kyro") -Force -ErrorAction SilentlyContinue
        Copy-Item -Path (Join-Path $library "*") -Destination (Join-Path $target "lib") -Recurse -Force
        if (-not $NoPath) { Set-KyroEnvironment $target }
    } finally {
        Remove-Item -Path $temporary -Recurse -Force -ErrorAction SilentlyContinue
    }

    Write-Host "installation completed successfully."
    if (-not $NoPath) {
        Write-Host "run 'kyro' to start it. other open terminals and editors must be restarted first."
    }
}

Install-Kyro
