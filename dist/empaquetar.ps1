# Empaqueta Grifo: el propio ejecutable es el instalador premium segun su nombre.
$ErrorActionPreference = 'Stop'

$version = '1.3.7'
if (Test-Path 'native/Cargo.toml') {
  $m = Select-String -Path 'native/Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
  if ($m) { $version = $m.Matches[0].Groups[1].Value }
}

$candidatos = @('native/target/release/grifo.exe', 'target/release/grifo.exe')
$origen = $candidatos | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $origen) {
  throw "No se encontro grifo.exe compilado en: $($candidatos -join ', ')"
}

$instalador = "dist/Grifo-$version-instalador.exe"
$portableExe = "dist/Grifo-$version-portable.exe"
$portableZip = "dist/Grifo-$version-portable.zip"

Copy-Item $origen $instalador -Force
Copy-Item $origen $portableExe -Force
Compress-Archive -Path $portableExe -DestinationPath $portableZip -Force

foreach ($archivo in @($instalador, $portableExe, $portableZip)) {
  if (-not (Test-Path $archivo)) { throw "Falta el archivo $archivo" }
  $tamano = (Get-Item $archivo).Length
  if ($tamano -le 1MB) { throw "$archivo pesa $tamano bytes, menos de 1 MB" }
  Write-Host "$archivo - $tamano bytes"
}
