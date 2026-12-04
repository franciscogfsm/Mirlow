# Downloads libusb-win32, the filter driver that lets Mirlow mirror an iPhone
# over its USB cable, and puts the files Mirlow ships in
# apps\desktop\src-tauri\resources\usb\ .
#
# 1.2.6.0 on purpose: it is the version proven with Apple's USB stack for
# iPhone screen capture (iPhoneMirror pins the same files). With 1.4.0.2 the
# iPhone switched to its capture mode but never sent a picture.
#
# The version is pinned and the download checked against a checksum taken
# from the official release. To move to another libusb-win32, change both
# values below, and test with a real iPhone.
#
#   .\scripts\fetch-libusb.ps1          fetch it if it is not there yet
#   .\scripts\fetch-libusb.ps1 -Force   fetch it again
param([switch]$Force)
$ErrorActionPreference = 'Stop'

$version = '1.2.6.0'
$sha256 = 'ac19715e6ace496d1a41df3714038ab0ad9b8059834ed65c55ff4e0b9ba0d2e9'

$repo = Split-Path $PSScriptRoot -Parent
$target = Join-Path $repo 'apps\desktop\src-tauri\resources\usb'
$marker = Join-Path $target 'VERSION'
if (-not $Force -and (Test-Path $marker) -and ((Get-Content $marker -Raw).Trim() -eq $version)) {
    "libusb-win32 $version is already in place."
    return
}

$work = Join-Path ([IO.Path]::GetTempPath()) "mirlow-libusb-$([guid]::NewGuid())"
New-Item -ItemType Directory -Force $work | Out-Null
try {
    $zip = Join-Path $work 'libusb.zip'
    $url = "https://sourceforge.net/projects/libusb-win32/files/libusb-win32-releases/$version/libusb-win32-bin-$version.zip/download"
    "Downloading $url"
    # SourceForge answers PowerShell's default user agent with a web page.
    Invoke-WebRequest $url -OutFile $zip -UseBasicParsing -UserAgent 'curl/8.0'
    $actual = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $sha256) { throw "The libusb-win32 download does not match its checksum ($actual)." }

    Expand-Archive $zip -DestinationPath $work
    $source = Join-Path $work "libusb-win32-bin-$version"

    if (Test-Path $target) { Remove-Item $target -Recurse -Force -Confirm:$false }
    New-Item -ItemType Directory -Force $target | Out-Null
    foreach ($file in 'libusb0.dll', 'libusb0.sys', 'install-filter.exe') {
        Copy-Item (Join-Path $source "bin\amd64\$file") $target
    }
    Copy-Item (Join-Path $source 'COPYING_LGPL.txt') (Join-Path $target 'LICENSE.txt')
    Set-Content $marker $version -Encoding ascii
    "libusb-win32 $version is in $target"
} finally {
    Remove-Item $work -Recurse -Force -Confirm:$false -ErrorAction SilentlyContinue
}
