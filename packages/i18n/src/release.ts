// Written by scripts/finish-release.ps1. Do not edit by hand.
//
// Describes the installer of the current release. The website shows the
// checksum and links to the VirusTotal report for it, so publish the site
// together with the installer this was generated from.
export const release = {
  dedicatedWebInstaller: true,
  windowsBytes: 27608006,
  linuxBytes: 22010066,
  version: "1.16.0",
  sha256: "5bc923fa4cf3ec5bf5233960c987e25e11b166bd40829b36d82b80313f80f419",
} as const;
