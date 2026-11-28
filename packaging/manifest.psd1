@{
    PackageDirectory = 'UnlockTheFps'
    Files = @(
        @{
            Source = 'packaging/release/QUICKSTART.txt'
            Destination = 'README.txt'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'UnlockTheFps.ini'
            Destination = 'natives/UnlockTheFps.ini'
            Deploy = $true
            PreserveOnDeploy = $true
        }
        @{
            Source = 'UnlockTheFps.zh-CN.ini'
            Destination = 'natives/UnlockTheFps.zh-CN.ini'
            Deploy = $true
            PreserveOnDeploy = $true
        }
        @{
            Source = 'packaging/release/README.md'
            Destination = 'docs/README.md'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'packaging/release/README.zh-CN.md'
            Destination = 'docs/README.zh-CN.md'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'packaging/UnlockTheFps.me3'
            Destination = 'UnlockTheFps.me3'
            Deploy = $true
            PreserveOnDeploy = $true
        }
        @{
            Source = 'LICENSE'
            Destination = 'licenses/LICENSE'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'NOTICE'
            Destination = 'licenses/NOTICE'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'LICENSES/UnlockTheFps-MIT.txt'
            Destination = 'licenses/LICENSES/UnlockTheFps-MIT.txt'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'LICENSES/uberhalit-MIT.txt'
            Destination = 'licenses/LICENSES/uberhalit-MIT.txt'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'third_party/Rust-COPYRIGHT-library.html'
            Destination = 'licenses/Rust-COPYRIGHT-library.html'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'LICENSE.md'
            Destination = 'licenses/LICENSE.md'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'THIRD_PARTY_NOTICES.md'
            Destination = 'licenses/THIRD_PARTY_NOTICES.md'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'RELEASE_NOTES.md'
            Destination = 'docs/RELEASE_NOTES.md'
            Deploy = $false
            PreserveOnDeploy = $false
        }
    )
}
