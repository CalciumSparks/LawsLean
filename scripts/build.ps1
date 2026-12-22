$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'env.ps1')
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
& cargo build --release --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
New-Item -ItemType Directory -Force -Path (Join-Path $Root 'dist') | Out-Null
Copy-Item -Force (Join-Path $Root 'target\release\lawslean.exe') (Join-Path $Root 'dist\lawslean.exe')
Write-Host ('Built ' + (Join-Path $Root 'dist\lawslean.exe'))
