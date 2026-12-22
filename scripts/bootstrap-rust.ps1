$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot
$Tools = Join-Path $Root '.tools'
$RustupHome = Join-Path $Tools 'rustup'
$CargoHome = Join-Path $Tools 'cargo'
New-Item -ItemType Directory -Force -Path $Tools, $RustupHome, $CargoHome | Out-Null
$env:RUSTUP_HOME = $RustupHome
$env:CARGO_HOME = $CargoHome
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
$cargo = Join-Path $CargoHome 'bin\cargo.exe'
$rustc = Join-Path $CargoHome 'bin\rustc.exe'
if (-not ((Test-Path -LiteralPath $cargo) -and (Test-Path -LiteralPath $rustc))) {
    $init = Join-Path $Tools 'rustup-init.exe'
    if (-not (Test-Path -LiteralPath $init)) {
        $url = 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe'
        Write-Host "Downloading $url"
        & curl.exe -fL --retry 3 --connect-timeout 20 -o $init $url
        if ($LASTEXITCODE -ne 0) { throw 'rustup-init download failed' }
    }
    Write-Host 'Installing project-local Rust GNU toolchain...'
    & $init -y --default-toolchain stable-x86_64-pc-windows-gnu --profile minimal --no-modify-path
    if ($LASTEXITCODE -ne 0) { throw "rustup-init failed with exit code $LASTEXITCODE" }
}
$env:Path = (Join-Path $CargoHome 'bin') + ';' + $env:Path
& $rustc --version
if ($LASTEXITCODE -ne 0) { throw 'rustc failed' }
& $cargo --version
if ($LASTEXITCODE -ne 0) { throw 'cargo failed' }
