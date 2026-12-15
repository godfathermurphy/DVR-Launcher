# Antivirus flags and false positives

DVR Launcher is a launcher: it downloads code, runs `git`, `cargo` and `winget`, starts
game executables and replaces itself when updating. Its binaries are also unsigned (no
release is signed yet) and new on every release. That mix is what heuristic engines score
as suspicious even when nothing is wrong.

The usual result is a VirusTotal page like this:

```
Trapmine   Malicious.high.ml.score
1/70 security vendors flagged this file as malicious
```

That is not a signature for a known threat. `Malicious.high.ml.score` is Trapmine's
machine-learning bucket, and it is the weakest kind of detection VirusTotal shows.
The file is still worth checking once, but the flag can be removed.

## If you are a player and see the flag

1. Compare the SHA-256 of your download with the digest on the GitHub release page,
   or with the one printed in the release's build log. The portable build and the
   installer both have their own digest.
2. Know that releases are not signed yet. `Get-AuthenticodeSignature .\DVR-Launcher.exe`
   shows `NotSigned` for the portable exe and the installer of every release so far, and
   Windows names no publisher for them. The SHA-256 check in step 1 is what shows that your
   file is the one the release published.
3. Read the source. Every release is built by the public
   [Build workflow](https://github.com/godfathermurphy/DVR-Launcher/actions/workflows/build.yml)
   from the tagged commit; nothing is added by hand.

An ML hit on an unsigned launcher like this one is common and proves nothing by itself.
Signing would not make Trapmine's model re-learn either, so report it (below) rather than
assume the worst.

Every build links to a new hash, so an old VirusTotal page says nothing about the next
release, in either direction. Report the release you actually published.

## If you maintain releases
### 1. Signing: not set up yet

No release is signed yet: the portable `DVR-Launcher.exe`, the setup and its uninstaller all
show `NotSigned`. Signing is the durable fix for reputation-based flags, because the OS
checks the certificate and its reputation carries over from one release to the next. Whether
and how to sign is the owner's decision; until then every release ships unsigned.

What to know before choosing a route:

- Code-signing keys issued since June 2023 must stay on a hardware token or an HSM, so a new
  certificate cannot be exported to a `.pfx` file. Signing goes through a signing service,
  a cloud HSM or the token itself.
- Routes:
  - [SignPath Foundation](https://signpath.org/) signs open-source projects for free; the
    certificate is in SignPath Foundation's name.
  - [Azure Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/faq)
    (formerly Trusted Signing) is a monthly subscription, open to organizations and, in some
    countries, to individuals; it shows the validated legal name.
  - An OV certificate from a certificate authority (Certum has an open-source offer), kept on
    its token or in a cloud HSM.
- `tauri.conf.json` already names `scripts/sign-windows.mjs` as its `signCommand`. The script
  signs only when a certificate thumbprint is set and otherwise leaves the build unsigned.
  The Build workflow's certificate step imports a `.pfx` secret, so a certificate on a token
  or HSM needs a different signing step there once signing is set up.
- Sign the portable `.exe` **and** the installer. An unsigned installer wrapping a signed exe
  still gets flagged.

### 2. Report the false positive

Do this for each release you publish, right after uploading. Keep it short and factual;
analysts need the hash and where to get the file.

Send to `fp@trapmine.com` (cc `support@trapmine.com`):

```
Subject: False positive: DVR Launcher <version> (Trapmine ML, VirusTotal)

Hello,

DVR Launcher is an open-source (GPL-3.0) Windows game launcher built with Rust and Tauri.

File: DVR-Launcher.exe (portable build, also wrapped by the NSIS installer in the release)
SHA-256: <digest>
Version: <version>
Download: <GitHub release asset URL>
Source: https://github.com/godfathermurphy/DVR-Launcher (built by the public GitHub Actions workflow)
Signature: unsigned (DVR Launcher releases are not signed yet)

Trapmine reports Malicious.high.ml.score on VirusTotal; the other vendors are clean.
It launches git, cargo and game executables and downloads project sources, which is
normal for a launcher. Please review and whitelist this build and the installer.

Thanks,
<name>
```

Then:

1. Open the VirusTotal page, press **Reanalyze** once Trapmine confirms (the row updates
   only on a new analysis).
2. Add a VirusTotal **community comment** with the SHA-256, the release link and a note
   that it is an unsigned/ML false positive. Players read those comments; a bare 1/70
   looks worse than it is.
3. Cast a community vote once you have an account.
4. If Microsoft Defender flags a release, submit the file to
   [Microsoft's file submission](https://www.microsoft.com/en-us/wdsi/filesubmission) as a
   wrong detection. That form is for a wrong verdict; no submission builds SmartScreen
   reputation for a new, unsigned file.

Trapmine was acquired by SonicWall and its VirusTotal engine is legacy; replies can take
days or never come. Report anyway, without waiting for a reply.

### 3. Keep the score down

- Release the same product name and publisher every time, and keep the version
  resources in `tauri.conf.json` (`productName`, `publisher`) accurate.
- Do not UPX-pack the exe; the installer's own compression is fine.
- Publish the portable exe and the installer as they are; a ZIP around the exe would hide a
  signature from some scanners once releases are signed.
- Re-check the previous release after publishing a new one. A new hash starts with no
  history, which is exactly why the report is per release.

## Statement from the maintainers

DVR Launcher has been flagged by one machine-learning engine, Trapmine, and that flag is a
**false positive**. We have no intention of distributing malware. The launcher is open
source under GPL-3.0-or-later, every release is built from a public commit by a public
workflow, and we are happy to show proof: the source, the build logs, the SHA-256 digests
and the steps to reproduce the build. Releases are not signed yet. Signing is the long-term
fix for this kind of flag, and we will report the outcome of each submission here.
