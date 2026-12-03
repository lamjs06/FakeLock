# Security tools — how to run them + FakeLock audit

Three tools installed 2026-12-02. What each is, how to run it, and whether it fits FakeLock.

| Tool | Type | Fits FakeLock? |
|---|---|---|
| **vibe-security** | Static code-audit skill | **Yes** — reads source. Already run (results below). |
| **playwright-mcp** | Browser-automation MCP server | Marginal — only the React promo in `promo/app`. |
| **vibe-pentest** | Black-box *web* pentest skill | **No live target** — FakeLock is a desktop app, not a web service. |

Why the mismatch: vibe-pentest and playwright drive **web** apps (crawl a URL, log in, hit APIs). FakeLock is PowerShell/WPF running on your desktop — nothing to point them at. They're installed and ready for your *next* web project.

---

## 1. vibe-security (works now)

Static audit of source for secret leaks, weak auth, weak crypto, client-trust bugs.

Run in Claude Code (this app):
```
/vibe-security
```
or just: `audit C:\Users\sonjl\FakeLock for security issues`

No install step to run — it's a skill, loads on demand. Results for FakeLock are in the **Audit findings** section below.

---

## 2. playwright-mcp (for web projects)

MCP server that lets Claude drive a real Chromium: click, type, screenshot, read DOM.

- Added to this project's MCP config already (`claude mcp add playwright`).
- **Restart Claude Code** once so the `mcp__playwright__*` tools load.
- Verify: `claude mcp list` should show `playwright ... ✔ Connected`.

Use it on the promo site:
```
cd C:\Users\sonjl\FakeLock\promo\app && npx remotion studio
```
then ask Claude: `open the promo studio in playwright and screenshot it`.

For any real web app: `use playwright to open https://myapp.local and test the login`.

---

## 3. vibe-pentest (for web projects)

Multi-agent black-box pentest skill. Needs a **web URL** and your authorization.

Python deps were installed (`python-docx matplotlib requests httpx playwright pyyaml mmh3` …) plus Chromium. One extra, only needed when you first run it:
```powershell
cd C:\Users\sonjl\.claude\skills\vibe-pentest
python scripts/run_gospider.py --download-only
```

Run it (only against sites you own / are authorized to test):
```
Use vibe-pentest to perform penetration testing on the following target:
Target URL: https://your-own-app.example
Authorization: User authorization obtained, scope covers all endpoints of the above target.
Enabled sub-Agents: api-agent, auth-agent, injection-agent
```
It writes an HTML + Word report into a `workspace_<timestamp>/` folder.

> Only point it at targets you own or have written permission to test. Running it against someone else's site is illegal.

---

## Audit findings — FakeLock (vibe-security)

FakeLock openly says it is a **cosmetic** lock, not real security. The items below are judged against that: I separate *disclosed-by-design* weaknesses from a real bug.

### High — Unverified auto-update runs a downloaded .exe

`installer/Settings.cs:674` (`InstallUpdate`)

The updater downloads `FakeLock.exe` from the latest GitHub release to `%TEMP%\FakeLock-update.exe`, then runs it:
```csharp
wc.DownloadFile(url, tmp);
...
Process.Start(tmp); Application.Current.Shutdown();
```
No signature check, no hash/checksum, no code-signing verification. Whatever the release URL serves gets executed with the user's privileges. If the GitHub account or a release asset is ever compromised, every "Update now" click is remote code execution. (TLS 1.2 is enforced, so a network MITM is mitigated — the realistic vector is a compromised release.)

**Fix:** publish a SHA-256 of each release's `FakeLock.exe` (in the release body or a `.sha256` asset), verify the downloaded file against it before `Process.Start`, and bail on mismatch. Code-signing the exe and checking the Authenticode signature is the stronger fix.

### Low / by-design (already disclosed in README + code comments)

1. **`password.txt` — unsalted SHA-256** (`lock.ps1:7`, `installer/Settings.cs:37`). Brute-forceable / rainbow-table-able. Disclosed. File is gitignored and untracked — no leak. *If you want it less bad:* use a slow salted KDF (PBKDF2/Argon2). Won't make it "real" security (Ctrl+Alt+Del still works) but stops trivial cracking.
2. **`autologon.ps1`** writes a blank `DefaultPassword` to Winlogon and turns off Windows sign-in. Documented warning present. Personal-machine only.
3. **`fix.ps1`** disables Windows' own Win+L lock. Documented. Personal-machine only.
4. **`csc.exe` compile on first run** (`lock.ps1:310`) — compiles bundled `.cs`, not downloaded code. Fine.

### Clean

- No hardcoded API keys / tokens anywhere (`.env.example` confirms there are none to configure).
- `.gitignore` correctly excludes `.env`, `.env.*`, `password.txt`.
- No network calls that execute remote script (`iex`/`Invoke-Expression` on downloaded content) — the only download-and-run is the updater above.

### Priority

1. **Add update verification** (High) — the one change worth making. SHA-256 check before `Process.Start`.
2. Optional: salted KDF for the password hash (Low).
