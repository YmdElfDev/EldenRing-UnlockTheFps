param(
    [switch]$NoDeploy,
    [string]$DeployDirectory,
    [string]$ModEngineRoot
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$ProjectRoot = $PSScriptRoot
$Target = 'x86_64-pc-windows-msvc'
$ManifestPath = Join-Path $ProjectRoot 'packaging/manifest.psd1'
$HasDeployDirectory = -not [string]::IsNullOrWhiteSpace($DeployDirectory)
$HasModEngineRoot = -not [string]::IsNullOrWhiteSpace($ModEngineRoot)

if ($NoDeploy -and ($HasDeployDirectory -or $HasModEngineRoot)) {
    throw '-NoDeploy cannot be combined with a deployment directory.'
}
if ($HasDeployDirectory -and $HasModEngineRoot) {
    throw 'Use either -DeployDirectory or the legacy -ModEngineRoot parameter, not both.'
}

Push-Location -LiteralPath $ProjectRoot
try {
    cargo build --locked --release --target $Target
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }

    $Dll = Join-Path $ProjectRoot "target/$Target/release/UnlockTheFps.dll"
    if (-not (Test-Path -LiteralPath $Dll)) {
        throw "Build completed but DLL was not found: $Dll"
    }

    if (-not $NoDeploy -and ($HasDeployDirectory -or $HasModEngineRoot)) {
        if ($HasDeployDirectory) {
            $Destination = [System.IO.Path]::GetFullPath($DeployDirectory)
        } else {
            $ModEngineRoot = [System.IO.Path]::GetFullPath($ModEngineRoot)
            $Destination = Join-Path $ModEngineRoot 'mods/eldenring/UnlockTheFps'
            $Destination = [System.IO.Path]::GetFullPath($Destination)
            Write-Warning '-ModEngineRoot uses the legacy mods/eldenring layout; prefer -DeployDirectory.'
        }
        New-Item -ItemType Directory -Force -Path $Destination | Out-Null
        Copy-Item -LiteralPath $Dll -Destination (Join-Path $Destination 'UnlockTheFps.dll') -Force

        $Manifest = Import-PowerShellDataFile -LiteralPath $ManifestPath
        foreach ($File in $Manifest.Files) {
            if (-not $File.Deploy) {
                continue
            }

            $Source = Join-Path $ProjectRoot $File.Source
            $DestinationFile = Join-Path $Destination $File.Destination
            if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) {
                throw "Required deployment file was not found: $($File.Source)"
            }
            if ($File.PreserveOnDeploy -and (Test-Path -LiteralPath $DestinationFile)) {
                continue
            }
            New-Item -ItemType Directory -Force -Path (Split-Path -Parent $DestinationFile) | Out-Null
            Copy-Item -LiteralPath $Source -Destination $DestinationFile -Force
        }

        Write-Host "Deployed to $Destination"
    } else {
        Write-Host "Built $Dll"
    }
} finally {
    Pop-Location
}
