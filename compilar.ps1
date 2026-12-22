# Compila Tiza. Uso: ./compilar.ps1 [app|tiro|check|test] [argumentos de cargo]
# «app» deja el programa listo para usar en Tiza.exe, en esta carpeta.
param([string]$Que='app',[Parameter(ValueFromRemainingArguments=$true)][string[]]$Resto)
$env:CARGO_TARGET_DIR=(Join-Path $PSScriptRoot '.build')
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_DEV_DEBUG_ASSERTIONS='false'
$env:CARGO_PROFILE_DEV_CODEGEN_UNITS='128'
$env:CARGO_PROFILE_DEV_OPT_LEVEL='0'
$env:CARGO_INCREMENTAL='1'
$env:RUSTFLAGS='-C link-arg=/STACK:16777216'
Push-Location (Join-Path $PSScriptRoot 'app')
try {
  switch($Que){
    'app'   { cargo +1.95.0 build --release -p tiza -j 8 @Resto }
    'tiro'  { cargo +1.95.0 build -p tiza --example tiro -j 8 @Resto }
    'check' { cargo +1.95.0 check -p tiza --all-targets -j 8 @Resto }
    'test'  { cargo +1.95.0 test -j 8 @Resto }
    default { throw "Opcion desconocida: $Que" }
  }
  $c=$LASTEXITCODE
} finally { Pop-Location }
if($c -eq 0 -and $Que -eq 'app'){ Copy-Item (Join-Path $PSScriptRoot '.build/release/tiza.exe') (Join-Path $PSScriptRoot 'Tiza.exe') -Force }
exit $c
