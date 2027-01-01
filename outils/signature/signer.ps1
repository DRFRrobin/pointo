# Signe UN programme Windows (exe, msi, désinstallateur) avec le certificat de code.
# Appelé par Tauri (`bundle.windows.signCommand`) pour chaque fichier, puis par release.yml
# pour la version portable. Le service est choisi par SIGNATURE_MODE (docs/SIGNATURE_WINDOWS.md).
param([Parameter(Mandatory = $true)][string]$Fichier)
$ErrorActionPreference = "Stop"
if (-not (Test-Path -LiteralPath $Fichier)) { throw "Fichier à signer introuvable : $Fichier" }

# Le signtool x64 le plus récent du SDK Windows.
$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" |
  Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1 -ExpandProperty FullName
if (-not $signtool) { throw "signtool.exe introuvable." }

# Les services de signature et d'horodatage passent par le réseau : trois essais.
for ($essai = 1; $essai -le 3; $essai++) {
  switch ($env:SIGNATURE_MODE) {
    "azure" {
      # Compte et profil : AZURE_ARTIFACT_SIGNING_* ; identifiants : AZURE_* (lus par l'outil).
      $env:SIGNTOOL_PATH = $signtool
      artifact-signing-cli -e $env:AZURE_ARTIFACT_SIGNING_ENDPOINT -d Pointo $Fichier
    }
    "ssl" {
      & $signtool sign /fd sha256 /tr http://ts.ssl.com /td sha256 /sha1 $env:SIGNATURE_EMPREINTE /d Pointo $Fichier
    }
    default { throw "SIGNATURE_MODE inconnu : « $env:SIGNATURE_MODE »." }
  }
  if ($LASTEXITCODE -eq 0) { exit 0 }
  Write-Host "Signature échouée (essai $essai sur 3)."
  if ($essai -lt 3) { Start-Sleep -Seconds (10 * $essai) }
}
throw "Impossible de signer $Fichier."
