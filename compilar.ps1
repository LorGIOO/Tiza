# Compila Tiza. Uso: ./compilar.ps1 [app|instalador|tiro|check|test] [argumentos de cargo]
# «app» deja el programa listo para usar en Tiza.exe, en esta carpeta; «instalador» deja también Tiza_<versión>_x64-setup.exe.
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
    { $_ -in 'app','instalador' } { cargo +1.95.0 build --release -p tiza -j 8 @Resto }
    'tiro'  { cargo +1.95.0 build -p tiza --example tiro -j 8 @Resto }
    'check' { cargo +1.95.0 check -p tiza --all-targets -j 8 @Resto }
    'test'  { cargo +1.95.0 test -j 8 @Resto }
    default { throw "Opcion desconocida: $Que" }
  }
  $c=$LASTEXITCODE
} finally { Pop-Location }
if($c -eq 0 -and $Que -in 'app','instalador'){ Copy-Item (Join-Path $PSScriptRoot '.build/release/tiza.exe') (Join-Path $PSScriptRoot 'Tiza.exe') -Force }
if($c -eq 0 -and $Que -eq 'instalador'){
  $nsis=(Get-Command makensis -ErrorAction SilentlyContinue).Source
  if(-not $nsis){ $nsis=@("${env:ProgramFiles(x86)}\NSIS\makensis.exe","$env:LOCALAPPDATA\tauri\NSIS\makensis.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1 }
  if(-not $nsis){ throw 'Falta NSIS 3: https://nsis.sourceforge.io/' }
  $v=[regex]::Match((Get-Content (Join-Path $PSScriptRoot 'app/Cargo.toml') -Raw),'(?m)^version = "([^"]+)"').Groups[1].Value
  & $nsis -V2 "-DVERSION=$v" "-DPROGRAMA=$(Join-Path $PSScriptRoot 'Tiza.exe')" "-DSALE=$(Join-Path $PSScriptRoot "Tiza_${v}_x64-setup.exe")" (Join-Path $PSScriptRoot 'instalador\tiza.nsi')
  $c=$LASTEXITCODE
}
exit $c
