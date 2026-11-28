[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Dll,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$SourceArchive,
    [Parameter(Mandatory)][string]$Destination
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $root
try {
    $commit = $null
    if (Test-Path -LiteralPath (Join-Path $root '.git')) {
        $commit = git rev-parse HEAD
        if ($LASTEXITCODE) { throw 'Unable to read the source commit' }
    }
    $compiler = rustc --version
    if ($LASTEXITCODE) { throw 'Unable to identify rustc' }
    $sysroot = rustc --print sysroot
    if ($LASTEXITCODE) { throw 'Unable to identify the Rust standard library' }
    $installedNotice = Join-Path $sysroot 'share/doc/rust/COPYRIGHT-library.html'
    $sourceNotice = Join-Path $root 'third_party/Rust-COPYRIGHT-library.html'
    if ((Get-FileHash -LiteralPath $installedNotice).Hash -ne (Get-FileHash -LiteralPath $sourceNotice).Hash) {
        throw 'The bundled Rust library notices must match the release compiler'
    }
    $info = [ordered]@{
        version = $Version
        source_commit = $commit
        source_tag = "v$Version"
        source_archive = $SourceArchive
        target = 'x86_64-pc-windows-msvc'
        rustc = $compiler
        dll = [ordered]@{bytes = (Get-Item -LiteralPath $Dll).Length; sha256 = (Get-FileHash -LiteralPath $Dll).Hash.ToLowerInvariant()}
    }
    if ($env:VCToolsVersion) { $info['msvc'] = $env:VCToolsVersion.Trim() }
    if ($env:WindowsSDKVersion) { $info['windows_sdk'] = $env:WindowsSDKVersion.TrimEnd('\') }
    [IO.File]::WriteAllText($Destination, (($info | ConvertTo-Json -Depth 4) + [Environment]::NewLine), [Text.UTF8Encoding]::new($false))
} finally { Pop-Location }
