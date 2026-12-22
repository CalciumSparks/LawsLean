$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'env.ps1')
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root
$exe = Join-Path $Root 'dist\lawslean.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw 'dist\lawslean.exe not found; run scripts\build.ps1 first' }
& $exe verify --input $Root --out (Join-Path $Root 'reports') --seven-zip 'D:\Program Files\7-Zip\7z.exe' @args
exit $LASTEXITCODE
