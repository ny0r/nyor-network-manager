# Read-only verification. This script never signs, installs or publishes anything.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Path,
    [Parameter(Mandatory)][ValidatePattern('^[0-9A-Fa-f]{40}$')][string]$ExpectedThumbprint
)
$ErrorActionPreference = 'Stop'
$hash = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
$signature = Get-AuthenticodeSignature -LiteralPath $Path
if ($signature.Status -ne 'Valid') { throw 'A trusted Authenticode signature is required.' }
if ($signature.SignerCertificate.Thumbprint -ne $ExpectedThumbprint) { throw 'Unexpected signing certificate.' }
if (!$signature.TimeStamperCertificate) { throw 'Timestamp required.' }
if ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -ne $hash) { throw 'File changed during inspection.' }
Write-Output "Verified publisher and timestamp for SHA256 $hash"
