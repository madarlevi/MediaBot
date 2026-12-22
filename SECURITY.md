# Security policy

## Supported versions
Only the [latest release](https://github.com/madarlevi/MediaBot/releases/latest) receives security fixes.

## Reporting a vulnerability
Please report privately through **[Security → Report a vulnerability](https://github.com/madarlevi/MediaBot/security/advisories/new)**, not in a public issue. Include the version, the steps, and what an attacker could gain. Do not include real API keys.

This is a volunteer project, so there is no guaranteed response time. You will be credited in the advisory unless you prefer otherwise.

## Of particular interest
- Any way to overwrite, delete or move a file without confirmation, or to write outside the chosen folder (for example through a crafted title from an online service)
- Leaking an API key or login to the interface, a log, the database or the wrong server
- Code execution through file names, subtitles, metadata or media files
- Problems in the installer or the release workflow

## How secrets are handled
Keys and logins are stored in Windows Credential Manager or the Linux keyring. The interface can set and remove them but never read them back. They are sent only to the service they belong to, over HTTPS.

## Checking a download
The downloads are **not code-signed**. Each release includes `SHA256SUMS.txt` and a build attestation proving that this repository's workflow made the file:
```
gh attestation verify MediaBot-Setup.exe --repo madarlevi/MediaBot
```
