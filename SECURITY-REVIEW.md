# Security Review

**Review date:** 2026-12-09
**Scope:** Repository source, scripts, build files, dependency manifests, and the local `reinstall-lock.ps1` file.

## Finding

### SR-1 — High: updater could launch an unverified download

**Affected code at review time:** `installer/Settings.cs:926-927, 957-971`
**Confidence:** 9/10

The updater treated GitHub's release asset SHA-256 digest as optional. If the digest was missing, it skipped checksum verification but still launched the downloaded executable. An attacker able to alter the asset download independently of the release metadata could therefore cause code to run as the user when they chose **Update now**.

**Remediation:** Require a digest matching `sha256:` followed by exactly 64 hexadecimal characters, then verify the downloaded file against it. Missing, malformed, or mismatched digests block the update, display an error, and the rejected download is deleted where possible. The implementation is in `installer/Settings.cs:101-111, 950-980`.

**Status:** Remediation is implemented in the current working tree; it has not yet been committed or published with the other pending code changes.

## Review coverage and limitations

The review covered authentication and settings-request authorization, PowerShell and C# process/file handling, installer and updater behavior, hardcoded credential literals, and the promo app's npm lockfile. No other confirmed vulnerabilities were reported in the reviewed scope.

Generated executables and DLLs, ignored local data, and ignored `node_modules` were not reviewed. The review did not include runtime testing or binary analysis, so this report is not a certification that those areas are secure.
