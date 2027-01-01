# Installe eSigner CKA (SSL.com) sur la machine de publication et charge le certificat de code
# dans le magasin Windows. Son empreinte est donnée aux étapes suivantes (SIGNATURE_EMPREINTE).
# Suit le guide SSL.com « How to Integrate eSigner CKA with CI/CD Tools ».
$ErrorActionPreference = "Stop"
$travail = Join-Path $env:RUNNER_TEMP "esigner"
$outil = Join-Path $travail "installe"
New-Item -ItemType Directory -Force $outil | Out-Null

Invoke-WebRequest -OutFile "$travail\cka.zip" "https://ssl.com/download/ssl-com-esigner-cka-1-0-3"
Expand-Archive -Force "$travail\cka.zip" "$travail\zip"
$installeur = Get-ChildItem "$travail\zip" -Recurse -Filter "*.exe" | Select-Object -First 1
if (-not $installeur) { throw "Installateur eSigner CKA introuvable dans l'archive." }
# Ce programme reçoit les identifiants : on ne lance que celui signé par SSL.com.
$signature = Get-AuthenticodeSignature $installeur.FullName
if ($signature.Status -ne "Valid" -or $signature.SignerCertificate.Subject -notmatch 'O="?(SSL Corp|SSL\.com)') {
  throw "L'installateur eSigner CKA n'est pas signé par SSL.com ($($signature.Status), $($signature.SignerCertificate.Subject))."
}
& $installeur.FullName /CURRENTUSER /VERYSILENT /SUPPRESSMSGBOXES "/DIR=$outil" | Out-Null

$avant = @(Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | ForEach-Object Thumbprint)
$cka = Join-Path $outil "eSignerCKATool.exe"
& $cka config -mode product -user $env:SSL_UTILISATEUR -pass $env:SSL_MOT_DE_PASSE -totp $env:SSL_TOTP -key "$travail\master.key" -r
& $cka unload
& $cka load

$certificat = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
  Where-Object { $_.Thumbprint -notin $avant } | Select-Object -First 1
if (-not $certificat) { throw "Aucun certificat de code reçu de SSL.com : vérifiez les secrets SSL_*." }
"SIGNATURE_EMPREINTE=$($certificat.Thumbprint)" >> $env:GITHUB_ENV
Write-Host "Certificat chargé : $($certificat.Subject), valable jusqu'au $($certificat.NotAfter)."
