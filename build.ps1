param(
    [switch]$NoDeploy,
    [string]$ModEngineRoot
)

$ErrorActionPreference = 'Stop'
$ProjectRoot = $PSScriptRoot
$Target = 'x86_64-pc-windows-msvc'

Push-Location -LiteralPath $ProjectRoot
try {
    cargo build --release --target $Target
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }

    $Dll = Join-Path $ProjectRoot "target/$Target/release/UnlockTheFps.dll"
    if (-not (Test-Path -LiteralPath $Dll)) {
        throw "Build completed but DLL was not found: $Dll"
    }

    if (-not $NoDeploy) {
        if ([string]::IsNullOrWhiteSpace($ModEngineRoot)) {
            $ModEngineRoot = Join-Path $ProjectRoot '../..'
        }
        $ModEngineRoot = [System.IO.Path]::GetFullPath($ModEngineRoot)
        $Destination = Join-Path $ModEngineRoot 'mods/eldenring/UnlockTheFps'
        $Destination = [System.IO.Path]::GetFullPath($Destination)
        New-Item -ItemType Directory -Force -Path $Destination | Out-Null
        Copy-Item -LiteralPath $Dll -Destination (Join-Path $Destination 'UnlockTheFps.dll') -Force

        $DestinationIni = Join-Path $Destination 'UnlockTheFps.ini'
        if (-not (Test-Path -LiteralPath $DestinationIni)) {
            Copy-Item -LiteralPath (Join-Path $ProjectRoot 'UnlockTheFps.ini') -Destination $DestinationIni
        }

        $DestinationChineseIni = Join-Path $Destination 'UnlockTheFps.zh-CN.ini'
        if (-not (Test-Path -LiteralPath $DestinationChineseIni)) {
            Copy-Item -LiteralPath (Join-Path $ProjectRoot 'UnlockTheFps.zh-CN.ini') -Destination $DestinationChineseIni
        }

        foreach ($Document in @('README.txt', 'README.zh-CN.txt', 'LICENSE.md', 'THIRD_PARTY_NOTICES.md')) {
            Copy-Item -LiteralPath (Join-Path $ProjectRoot $Document) -Destination (Join-Path $Destination $Document) -Force
        }

        Write-Host "Deployed to $Destination"
    }
} finally {
    Pop-Location
}
