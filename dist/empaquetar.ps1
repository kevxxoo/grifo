# Empaqueta Grifo: instalador y portable son binarios DISTINTOS.
# - grifo.exe        -> portable (nunca abre como instalador, se renombre como se renombre)
# - grifo-setup.exe  -> instalador premium con el portable embebido (GRIFO_PAYLOAD);
#                       siempre abre como instalador, se renombre como se renombre.
# El workflow compila primero el portable y luego grifo-setup con
# GRIFO_PAYLOAD apuntando a ese portable.
$ErrorActionPreference = 'Stop'

$version = '1.3.9'
if (Test-Path 'native/Cargo.toml') {
  $m = Select-String -Path 'native/Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
  if ($m) { $version = $m.Matches[0].Groups[1].Value }
}

function Buscar-Binario($nombre) {
  $candidatos = @("native/target/release/$nombre", "target/release/$nombre")
  $hallado = $candidatos | Where-Object { Test-Path $_ } | Select-Object -First 1
  if (-not $hallado) {
    throw "No se encontro $nombre compilado en: $($candidatos -join ', ')"
  }
  return $hallado
}

$origenPortable = Buscar-Binario 'grifo.exe'
$origenInstalador = Buscar-Binario 'grifo-setup.exe'

# Si el instalador no lleva el portable embebido (compilado sin
# GRIFO_PAYLOAD, p. ej. un workflow que compila todo de una vez), se
# recompila aqui mismo apuntando al portable ya compilado.
if ((Get-Item $origenInstalador).Length -le (Get-Item $origenPortable).Length) {
  Write-Host 'Instalador sin payload: recompilando grifo-setup con GRIFO_PAYLOAD...'
  $env:GRIFO_PAYLOAD = (Resolve-Path $origenPortable).Path
  Push-Location native
  try {
    cargo build --release --bin grifo-setup
    if ($LASTEXITCODE -ne 0) { throw "cargo build grifo-setup fallo con codigo $LASTEXITCODE" }
  } finally {
    Pop-Location
  }
  $origenInstalador = Buscar-Binario 'grifo-setup.exe'
}

$instalador = "dist/Grifo-$version-instalador.exe"
$portableExe = "dist/Grifo-$version-portable.exe"
$portableZip = "dist/Grifo-$version-portable.zip"

Copy-Item $origenInstalador $instalador -Force
Copy-Item $origenPortable $portableExe -Force
Compress-Archive -Path $portableExe -DestinationPath $portableZip -Force

foreach ($archivo in @($instalador, $portableExe, $portableZip)) {
  if (-not (Test-Path $archivo)) { throw "Falta el archivo $archivo" }
  $tamano = (Get-Item $archivo).Length
  if ($tamano -le 1MB) { throw "$archivo pesa $tamano bytes, menos de 1 MB" }
  Write-Host "$archivo - $tamano bytes"
}

# El instalador lleva el portable embebido: debe pesar claramente mas que el
# portable solo. Si no, se compilo sin GRIFO_PAYLOAD y no sirve.
$tamInstalador = (Get-Item $instalador).Length
$tamPortable = (Get-Item $portableExe).Length
if ($tamInstalador -le $tamPortable) {
  throw "El instalador ($tamInstalador bytes) no pesa mas que el portable ($tamPortable bytes): falta el payload embebido (GRIFO_PAYLOAD)."
}
