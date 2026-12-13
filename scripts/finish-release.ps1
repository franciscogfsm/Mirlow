# The second half of building a release, run on the installer in .\release\
# once it is final (for a published release: after it has been code-signed,
# since signing changes the file). Writes:
#   Mirlow-Update-x64.exe       the same installer, for the updater (kept apart so
#                               updates do not count as downloads)
#   Mirlow-Setup.exe            the same installer, for the website's button (so
#                               the site's downloads are counted apart)
#   Mirlow-Update-amd64.deb     the same for the Linux package, if
#                               scripts\build-linux.ps1 made one
#   latest.json                 what the app's updater reads: the newest version
#                               and the installer's updater signature
#   SHA256SUMS.txt              checksums of everything in .\release\
#   packages\i18n\src\release.ts  the version and checksum the website shows
#
# The updater key comes from TAURI_SIGNING_PRIVATE_KEY (the key itself) or
# else from the file -UpdaterKey.
param(
    # The key that signs updates. Installed copies of Mirlow only accept an
    # update signed with it, so keep a backup: without it, no release can
    # reach them through the updater again.
    [string]$UpdaterKey = (Join-Path $env:USERPROFILE '.tauri\mirlow-updater.key')
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent

$release = Join-Path $repo 'release'
$installer = Join-Path $release 'Mirlow-Setup-x64.exe'
if (-not (Test-Path $installer)) { throw "No installer at $installer. Run scripts\build-installer.ps1 first." }
$version = (Get-Content (Join-Path $repo 'apps\desktop\src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json).version

# The updater's signature. The key has no password; with none given, Tauri
# assumes an empty one.
$keyArgs = @()
if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
    if (-not (Test-Path $UpdaterKey)) {
        throw "The update signing key is missing: $UpdaterKey. Restore it from your backup."
    }
    $keyArgs = '--private-key-path', $UpdaterKey
}
function Get-UpdateSignature([string]$File) {
    # Through node rather than npm, which would split the paths at their spaces.
    # Input is piped in so it never asks for the password at a terminal: what is
    # typed there is not taken as the empty password the key has.
    '' | node (Join-Path $repo 'node_modules\@tauri-apps\cli\tauri.js') signer sign @keyArgs --app-version $version $File | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "Signing the update failed (exit code $LASTEXITCODE)." }
    $signature = (Get-Content "$File.sig" -Raw).Trim()
    Remove-Item "$File.sig"
    $signature
}
$signature = Get-UpdateSignature $installer

# The updater downloads its own copy of the installer, so GitHub's download
# count of Mirlow-Setup-x64.exe is only people downloading it, not updates.
# Same bytes, so the same updater signature.
Copy-Item $installer (Join-Path $release 'Mirlow-Update-x64.exe') -Force
# The website's download button gets a copy of its own too, so GitHub counts
# downloads from the site (Mirlow-Setup.exe) apart from those from GitHub.
Copy-Item $installer (Join-Path $release 'Mirlow-Setup.exe') -Force

# The updater's manifest, pointing at that copy.
$manifest = [ordered]@{
    version   = $version
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = [ordered]@{
        'windows-x86_64' = [ordered]@{
            signature = $signature
            url       = "https://github.com/franciscogfsm/Mirlow/releases/download/v$version/Mirlow-Update-x64.exe"
        }
    }
}
# The Linux package, the same way. An installed .deb looks for linux-x86_64-deb.
$deb = Join-Path $release 'Mirlow-amd64.deb'
if (Test-Path $deb) {
    $manifest.platforms['linux-x86_64-deb'] = [ordered]@{
        signature = Get-UpdateSignature $deb
        url       = "https://github.com/franciscogfsm/Mirlow/releases/download/v$version/Mirlow-Update-amd64.deb"
    }
    Copy-Item $deb (Join-Path $release 'Mirlow-Update-amd64.deb') -Force
}
# Without a byte-order mark, which the updater's JSON parser rejects.
[IO.File]::WriteAllText((Join-Path $release 'latest.json'), ($manifest | ConvertTo-Json -Depth 4))

$sums = Get-ChildItem $release -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' } | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name
}
Set-Content (Join-Path $release 'SHA256SUMS.txt') $sums -Encoding ascii

# What the website says about this build: its version and the installer's
# checksum (which is also what its VirusTotal link is made from).
$hash = (Get-FileHash $installer -Algorithm SHA256).Hash.ToLower()
$releaseInfo = @(
    '// Written by scripts/finish-release.ps1. Do not edit by hand.'
    '//'
    '// Describes the installer of the current release. The website shows the'
    '// checksum and links to the VirusTotal report for it, so publish the site'
    '// together with the installer this was generated from.'
    'export const release = {'
    '  dedicatedWebInstaller: true,'
    "  windowsBytes: $((Get-Item $installer).Length),"
    "  linuxBytes: $(if (Test-Path $deb) { (Get-Item $deb).Length } else { 0 }),"
    "  version: `"$version`","
    "  sha256: `"$hash`","
    '} as const;'
)
Set-Content (Join-Path $repo 'packages\i18n\src\release.ts') $releaseInfo -Encoding ascii

'Installer: {0} ({1:N1} MB)' -f $installer, ((Get-Item $installer).Length / 1MB)
