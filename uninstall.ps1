# Removes Kyro from the current user:
#   irm https://raw.githubusercontent.com/externref/kyro/main/uninstall.ps1 | iex
param(
    # where Kyro is installed
    [string]$Directory = (Join-Path $HOME ".kyro"),
    # leave PATH and KYRO_HOME alone
    [switch]$NoPath
)

function Remove-KyroFiles([string]$Directory) {
    # a clone of the repository also has a lib folder, which must not be lost
    if (Test-Path -LiteralPath (Join-Path $Directory "src\bootstrap.kyro")) {
        throw "$Directory is the source code of Kyro, not an installation."
    }
    $library = Join-Path $Directory "lib"
    $binaries = @()
    if (Test-Path -LiteralPath $Directory) {
        # install.ps1 renames the previous binary when it updates Kyro
        $binaries = @(Get-ChildItem -LiteralPath $Directory -File | Where-Object { $_.Name -eq "kyro.exe" -or $_.Name -like "kyro-old-*.exe" })
    }
    if (-not $binaries -and -not (Test-Path -LiteralPath (Join-Path $library "math.kyro"))) {
        Write-Host "kyro is not installed in $Directory."
        return
    }

    Write-Host "removing kyro from $Directory..."
    foreach ($binary in $binaries) {
        try {
            Remove-Item -LiteralPath $binary.FullName -Force
        } catch {
            throw "Couldn't remove $($binary.FullName). Close editors and terminals that are using Kyro and try again."
        }
    }
    if (Test-Path -LiteralPath $library) {
        Remove-Item -LiteralPath $library -Recurse -Force
    }
    # other files in the folder don't belong to Kyro
    if (Get-ChildItem -LiteralPath $Directory -Force) {
        Write-Host "$Directory has other files, so it was kept."
    } else {
        Remove-Item -LiteralPath $Directory -Force
    }
}

function Remove-KyroEnvironment([string]$Directory) {
    # reads and writes the registry directly to keep variables such as %USERPROFILE% in PATH
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey("Environment")
    try {
        $path = [string]$key.GetValue("Path", "", "DoNotExpandEnvironmentNames")
        $entries = @($path.Split(";") | Where-Object { $_ })
        $kept = @($entries | Where-Object { [Environment]::ExpandEnvironmentVariables($_).TrimEnd("\") -ne $Directory })
        if ($kept.Count -ne $entries.Count) {
            $key.SetValue("Path", ($kept -join ";"), "ExpandString")
        }
    } finally {
        $key.Close()
    }

    # KYRO_HOME can belong to an installation in another folder
    $current = [Environment]::GetEnvironmentVariable("KYRO_HOME", "User")
    if ($current -and $current.TrimEnd("\") -eq $Directory) {
        [Environment]::SetEnvironmentVariable("KYRO_HOME", $null, "User")
    } else {
        # setting any variable tells other programs that PATH has changed
        [Environment]::SetEnvironmentVariable("KYRO_UNINSTALLED", $null, "User")
    }

    if ($env:KYRO_HOME -and $env:KYRO_HOME.TrimEnd("\") -eq $Directory) {
        Remove-Item Env:\KYRO_HOME
    }
    $env:Path = @($env:Path.Split(";") | Where-Object { $_.TrimEnd("\") -ne $Directory }) -join ";"
}

function Uninstall-Kyro {
    $ErrorActionPreference = "Stop"
    $target = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Directory).TrimEnd("\")
    Remove-KyroFiles $target
    if (-not $NoPath) { Remove-KyroEnvironment $target }
    Write-Host "done. restart other open terminals to forget its environment variables."
}

Uninstall-Kyro
