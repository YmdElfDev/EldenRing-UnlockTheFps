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
            Source = 'docs/release/README.md'
            Destination = 'README.md'
            Deploy = $true
            PreserveOnDeploy = $false
        }
        @{
            Source = 'docs/release/README.zh-CN.md'
            Destination = 'README.zh-CN.md'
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
