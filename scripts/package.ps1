[CmdletBinding()]
param(
    [switch]$NoBuild,
    [string]$OutputDirectory,
    [string]$Tag
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$ProjectRoot = Split-Path -Parent $PSScriptRoot
$Target = 'x86_64-pc-windows-msvc'
$ManifestPath = Join-Path $ProjectRoot 'packaging/manifest.psd1'

if ([string]::IsNullOrWhiteSpace($OutputDirectory)) {
    $OutputDirectory = Join-Path $ProjectRoot 'dist'
}
$OutputDirectory = [System.IO.Path]::GetFullPath($OutputDirectory)

Push-Location -LiteralPath $ProjectRoot
try {
    $MetadataJson = cargo metadata --locked --no-deps --format-version 1
    if ($LASTEXITCODE -ne 0) {
        throw "cargo metadata failed with exit code $LASTEXITCODE"
    }
    $Metadata = $MetadataJson | ConvertFrom-Json
    $Version = $Metadata.packages[0].version
    $ExpectedTag = "v$Version"

    if ([string]::IsNullOrWhiteSpace($Tag)) {
        $Tag = $ExpectedTag
    } elseif ($Tag -cne $ExpectedTag) {
        throw "Package tag '$Tag' does not match Cargo.toml version '$ExpectedTag'."
    }

    $ReleaseNotes = Get-Content -Raw -LiteralPath (Join-Path $ProjectRoot 'RELEASE_NOTES.md')
    $ExpectedHeading = "# UnlockTheFps $Version"
    if (-not $ReleaseNotes.TrimStart().StartsWith($ExpectedHeading, [System.StringComparison]::Ordinal)) {
        throw "RELEASE_NOTES.md must start with '$ExpectedHeading'."
    }
    foreach ($ReleaseReadme in @('packaging/release/README.md', 'packaging/release/README.zh-CN.md')) {
        $ReadmeText = Get-Content -Raw -LiteralPath (Join-Path $ProjectRoot $ReleaseReadme)
        if (-not $ReadmeText.TrimStart().StartsWith($ExpectedHeading, [System.StringComparison]::Ordinal)) {
            throw "$ReleaseReadme must start with '$ExpectedHeading'."
        }
    }

    $SourceCommit = git rev-parse HEAD
    if ($LASTEXITCODE) { throw 'Packaging requires a Git checkout' }
    $Pending = git status --porcelain --untracked-files=normal
    if ($LASTEXITCODE -or $Pending) { throw 'Commit the release inputs and package from a clean checkout' }
    $Tracked = @(git -c core.quotepath=false ls-files)
    if ($LASTEXITCODE -or ($Tracked -match '(?i)(^|/)(AGENTS\.md|publishing|\.agents|local|state|evidence)(/|$)|\.(dll|exe|zip|log|bbcode|png)$')) {
        throw 'Non-public file in the source inventory'
    }
    if ($NoBuild) {
        & (Join-Path $ProjectRoot 'build.ps1') -NoDeploy
    } else {
        & (Join-Path $PSScriptRoot 'build.ps1')
    }

    $Dll = Join-Path $ProjectRoot "target/$Target/release/UnlockTheFps.dll"
    if (-not (Test-Path -LiteralPath $Dll -PathType Leaf)) {
        throw "Release DLL was not found: $Dll"
    }

    $Manifest = Import-PowerShellDataFile -LiteralPath $ManifestPath
    $StagingRoot = Join-Path $OutputDirectory "staging-$Tag"
    $OutputPrefix = $OutputDirectory.TrimEnd(
        [System.IO.Path]::DirectorySeparatorChar,
        [System.IO.Path]::AltDirectorySeparatorChar
    ) + [System.IO.Path]::DirectorySeparatorChar
    if (-not $StagingRoot.StartsWith($OutputPrefix, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Staging directory is outside the requested output directory: $StagingRoot"
    }
    $PackageDirectory = Join-Path $StagingRoot $Manifest.PackageDirectory
    $ArchiveName = "UnlockTheFps-$Tag-win64.zip"
    $ArchivePath = Join-Path $OutputDirectory $ArchiveName
    $ChecksumPath = "$ArchivePath.sha256"

    New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
    $SourceArchiveName = "UnlockTheFps-$Tag-source.zip"
    $SourceArchivePath = Join-Path $OutputDirectory $SourceArchiveName
    foreach ($path in @($StagingRoot, $ArchivePath, $ChecksumPath, $SourceArchivePath, "$SourceArchivePath.sha256")) {
        if (Test-Path -LiteralPath $path) { throw "Release output already exists. Select a fresh output directory: $path" }
    }
    New-Item -ItemType Directory -Path $PackageDirectory -Force | Out-Null

    $Natives = New-Item -ItemType Directory -Path (Join-Path $PackageDirectory 'natives')
    Copy-Item -LiteralPath $Dll -Destination $Natives.FullName
    foreach ($File in $Manifest.Files) {
        $Source = Join-Path $ProjectRoot $File.Source
        if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) {
            throw "Required package file was not found: $($File.Source)"
        }
        $Destination = Join-Path $PackageDirectory $File.Destination
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $Destination) | Out-Null
        Copy-Item -LiteralPath $Source -Destination $Destination
    }

    & (Join-Path $PSScriptRoot 'write-build-info.ps1') -Dll (Join-Path $Natives.FullName 'UnlockTheFps.dll') -Version $Version -SourceArchive $SourceArchiveName -Destination (Join-Path $PackageDirectory 'docs/BUILD_INFO.json')
    git archive --format=zip "--prefix=UnlockTheFps-$Tag-source/" "--output=$SourceArchivePath" $SourceCommit
    if ($LASTEXITCODE) { throw 'Cannot package corresponding source' }
    $sourceHash = (Get-FileHash -LiteralPath $SourceArchivePath).Hash.ToLowerInvariant()
    "$sourceHash  $SourceArchiveName" | Set-Content -LiteralPath "$SourceArchivePath.sha256" -Encoding ascii
    Compress-Archive -LiteralPath $PackageDirectory -DestinationPath $ArchivePath -CompressionLevel Optimal

    $Hash = (Get-FileHash -LiteralPath $ArchivePath -Algorithm SHA256).Hash.ToLowerInvariant()
    "$Hash  $ArchiveName" | Set-Content -LiteralPath $ChecksumPath -Encoding ascii

    $ExpectedFiles = @('natives/UnlockTheFps.dll', 'docs/BUILD_INFO.json') + @($Manifest.Files | ForEach-Object { $_.Destination })
    $ActualFiles = @(Get-ChildItem -LiteralPath $PackageDirectory -Recurse -File | ForEach-Object { $_.FullName.Substring($PackageDirectory.Length + 1).Replace('\','/') })
    $MissingFiles = @($ExpectedFiles | Where-Object { $_ -notin $ActualFiles })
    $UnexpectedFiles = @($ActualFiles | Where-Object { $_ -notin $ExpectedFiles })
    if ($MissingFiles.Count -ne 0 -or $UnexpectedFiles.Count -ne 0) {
        throw "Package validation failed. Missing: $($MissingFiles -join ', '); unexpected: $($UnexpectedFiles -join ', ')."
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $Archive = [System.IO.Compression.ZipFile]::OpenRead($ArchivePath)
    try {
        $ExpectedEntries = @($ExpectedFiles | ForEach-Object { "$($Manifest.PackageDirectory)/$_" })
        $ActualEntries = @(
            $Archive.Entries |
                Where-Object { -not [string]::IsNullOrEmpty($_.Name) } |
                ForEach-Object { $_.FullName.Replace('\', '/') }
        )
        $MissingEntries = @($ExpectedEntries | Where-Object { $_ -notin $ActualEntries })
        $UnexpectedEntries = @($ActualEntries | Where-Object { $_ -notin $ExpectedEntries })
        if ($MissingEntries.Count -ne 0 -or $UnexpectedEntries.Count -ne 0) {
            throw "Archive validation failed. Missing: $($MissingEntries -join ', '); unexpected: $($UnexpectedEntries -join ', ')."
        }
    } finally {
        $Archive.Dispose()
    }

    & python (Join-Path $PSScriptRoot 'verify-archives.py') $OutputDirectory
    if ($LASTEXITCODE) { throw 'Archive verification failed' }

    Write-Host "Package directory: $PackageDirectory"
    Write-Host "Archive: $ArchivePath"
    Write-Host "SHA-256: $Hash"

    [pscustomobject]@{
        Version = $Version
        Tag = $Tag
        PackageDirectory = $PackageDirectory
        ArchivePath = $ArchivePath
        ChecksumPath = $ChecksumPath
        Sha256 = $Hash
        SourceArchivePath = $SourceArchivePath
    }
} finally {
    Pop-Location
}
