@{
    PackageDirectory = 'UnlockTheFps'
    Files = @(
        @{
            Source = 'UnlockTheFps.ini'
            Destination = 'UnlockTheFps.ini'
            Deploy = $true
            PreserveOnDeploy = $true
        }
        @{
            Source = 'UnlockTheFps.zh-CN.ini'
            Destination = 'UnlockTheFps.zh-CN.ini'
            Deploy = $true
            PreserveOnDeploy = $true
        }
        @{
            Source = 'packaging/release/README.md'
            Destination = 'README.md'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'packaging/release/README.zh-CN.md'
            Destination = 'README.zh-CN.md'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'packaging/UnlockTheFps.me3'
            Destination = 'UnlockTheFps.me3'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'LICENSE'
            Destination = 'LICENSE'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'NOTICE'
            Destination = 'NOTICE'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'LICENSES/UnlockTheFps-MIT.txt'
            Destination = 'LICENSES/UnlockTheFps-MIT.txt'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'LICENSES/uberhalit-MIT.txt'
            Destination = 'LICENSES/uberhalit-MIT.txt'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'third_party/Rust-COPYRIGHT-library.html'
            Destination = 'Rust-COPYRIGHT-library.html'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'LICENSE.md'
            Destination = 'LICENSE.md'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'THIRD_PARTY_NOTICES.md'
            Destination = 'THIRD_PARTY_NOTICES.md'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'RELEASE_NOTES.md'
            Destination = 'RELEASE_NOTES.md'
            Deploy = $false
            PreserveOnDeploy = $false
        }
    )
}
