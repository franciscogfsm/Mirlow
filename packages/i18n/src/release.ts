// Written by scripts/finish-release.ps1. Do not edit by hand.
//
// Describes the installer of the current release. The website shows the
// checksum and links to the VirusTotal report for it, so publish the site
// together with the installer this was generated from.
export const release = {
  dedicatedWebInstaller: true,
  windowsBytes: 27598748,
  linuxBytes: 22010756,
  version: "1.16.1",
  sha256: "5d4a35ecd037d036ce7c40932ea4f423a0b97d3e2a9497780d3ab72f375c8254",
} as const;
