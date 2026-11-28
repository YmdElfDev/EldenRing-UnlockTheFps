[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    cargo fmt --all -- --check
    if ($LASTEXITCODE) { throw 'cargo fmt failed' }
    cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings
    if ($LASTEXITCODE) { throw 'cargo clippy failed' }
    cargo test --locked --all-targets --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw 'cargo test failed' }
    & ./build.ps1 -NoDeploy
} finally { Pop-Location }
