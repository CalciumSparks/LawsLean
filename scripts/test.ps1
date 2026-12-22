$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'env.ps1')
Set-Location (Join-Path $PSScriptRoot '..')
& cargo test --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
