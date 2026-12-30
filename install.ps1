# Builds Kyro with Rust and installs it for the current user:
#   irm https://raw.githubusercontent.com/externref/kyro/main/install.ps1 | iex
param(
    # the release to download instead of building Kyro, such as 2.0.0 or latest
    [string]$Version = $env:KYRO_VERSION,
    # the archive of a release that is already on this computer
    [string]$Archive,
    # build Kyro with Rust, which is the default
    [switch]$Source,
    # where to install Kyro
    [string]$Directory = (Join-Path $HOME ".kyro"),
    # leave PATH and KYRO_HOME alone
    [switch]$NoPath
)

function Get-KyroSource([string]$Folder) {
    # there is no repository around this script when it is piped into iex
    if ($PSScriptRoot -and (Test-Path (Join-Path $PSScriptRoot "src\bootstrap.kyro"))) {
        return $PSScriptRoot
    }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $url = "https://github.com/externref/kyro/archive/refs/heads/main.zip"
    Write-Host "downloading the source code of kyro..."
    $archive = Join-Path $Folder "source.zip"
    try {
        Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $archive
    } catch {
        throw "Couldn't download ${url}: $($_.Exception.Message)"
    }
    Expand-Archive -Path $archive -DestinationPath $Folder
    return Join-Path $Folder "kyro-main"
}

function Get-KyroArchive([string]$Version, [string]$Folder) {
    if (-not [Environment]::Is64BitOperatingSystem) {
        throw "Kyro needs a 64-bit version of Windows."
    }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $name = "kyro-windows-x64.zip"
    $releases = "https://github.com/externref/kyro/releases"
    $url = "$releases/download/v$($Version.TrimStart('v'))"
    if ($Version -eq "latest") {
        $url = "$releases/latest/download"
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
        if ($Source -or -not ($Version -or $Archive)) {
            if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
                throw "Kyro is built with Rust. Install it from https://rust-lang.org/tools/install/, restart your terminal and try again."
            }
            $folder = Get-KyroSource $temporary
            Write-Host "building the kyro binary in release mode, which can take a few minutes..."
            Push-Location $folder
            try {
                cargo build --release --locked --target-dir target
                if ($LASTEXITCODE -ne 0) { throw "The build failed." }
            } finally {
                Pop-Location
            }
            $binary = Join-Path $folder "target\release\kyro.exe"
            $library = Join-Path $folder "lib"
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
