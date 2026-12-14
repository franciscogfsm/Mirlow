// Written by scripts/finish-release.ps1. Do not edit by hand.
//
// Describes the installer of the current release. The website shows the
// checksum and links to the VirusTotal report for it, so publish the site
// together with the installer this was generated from.
export const release = {
  dedicatedWebInstaller: true,
  windowsBytes: 27602684,
  linuxBytes: 22030714,
  version: "1.16.2",
  sha256: "e8a7443ed78e8fdf22d224a34283d5214ca61a13cda1e32007aeefe4f39fce5d",
} as const;
