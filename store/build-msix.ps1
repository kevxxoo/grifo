# Construye Grifo-1.3.10.msix en Windows (la VM Linux no tiene makeappx).
# Requisitos: Windows 10/11 + Windows SDK (makeappx.exe y mt.exe en PATH
# o en "C:\Program Files (x86)\Windows Kits\10\bin\<version>\x64").
# Uso:
#   .\build-msix.ps1 -IdentityName "12345KxxQva.Grifo" `
#                    -Publisher "CN=XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX" `
#                    -PublisherDisplayName "KxxQva"
# Los tres valores salen de Partner Center > Product identity.
# El .msix sale SIN firmar: la Store lo firma al publicar. Para probarlo
# en local hace falta firmarlo con un certificado propio cuyo Publisher
# coincida, o usar el modo desarrollador.
param(
  [Parameter(Mandatory=$true)][string]$IdentityName,
  [Parameter(Mandatory=$true)][string]$Publisher,
  [Parameter(Mandatory=$true)][string]$PublisherDisplayName
)
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$work = Join-Path $env:TEMP "grifo-msix-build"
if (Test-Path $work) { Remove-Item $work -Recurse -Force }
Copy-Item (Join-Path $root "package") $work -Recurse

# 1. Identidad real en el manifiesto
$manifest = Join-Path $work "AppxManifest.xml"
(Get-Content $manifest -Raw) `
  -replace "\{\{PACKAGE_IDENTITY_NAME\}\}", $IdentityName `
  -replace "\{\{PUBLISHER_CN\}\}", $Publisher `
  -replace "\{\{PUBLISHER_DISPLAY_NAME\}\}", $PublisherDisplayName |
  Set-Content $manifest -Encoding UTF8
if ((Get-Content $manifest -Raw) -match "\{\{") { throw "Quedan placeholders sin sustituir" }

# 2. Exe de la Store en asInvoker (sin requireAdministrator).
#    La elevacion se pide bajo demanda desde la app; ver
#    ELEVACION-Y-CERTIFICACION.md. mt.exe reescribe el manifiesto incrustado.
$asInvoker = Join-Path $work "grifo-store.manifest"
@'
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.3.10.0" name="KxxQva.Grifo" type="win32"/>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges>
      <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
    </requestedPrivileges></security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}"/>
    </application>
  </compatibility>
</assembly>
'@ | Set-Content $asInvoker -Encoding UTF8
$exe = Join-Path $work "Grifo.exe"
& mt.exe -nologo -manifest $asInvoker "-outputresource:$exe;#1"
if ($LASTEXITCODE -ne 0) { throw "mt.exe fallo" }
Remove-Item $asInvoker

# 3. Empaquetar (sin firmar; firma la Store)
$out = Join-Path $root "Grifo-1.3.10.msix"
& makeappx.exe pack /d $work /p $out /o
if ($LASTEXITCODE -ne 0) { throw "makeappx fallo" }
Write-Host "Listo: $out"
Write-Host "Subelo en Partner Center > tu app > Start submission > Packages."
