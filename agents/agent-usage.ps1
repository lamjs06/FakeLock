# Refreshes the usage snapshots FakeLock's usage pill reads (agents\<name>-usage.json), off the UI thread.
# lock.ps1 starts it hidden when the pill opens. Each file: {"rows":[{"label","left" (% left),"resets_at" (epoch) or "note"}]}.
# A source that fails (offline, app closed) keeps its last file, so the pill shows it "as of" then.
param([string]$Dir = $PSScriptRoot)
$ErrorActionPreference = 'Stop'
function Save-Usage([string]$name, $rows) {
  if (-not @($rows).Count) { return }
  $tmp = Join-Path $Dir "$name-usage.tmp"
  ConvertTo-Json @{ rows = @($rows) } -Depth 4 | Set-Content $tmp -Encoding UTF8
  Move-Item $tmp (Join-Path $Dir "$name-usage.json") -Force
}

# GitHub Copilot: the plan's premium requests (chat and completions are unlimited), via the gh login
try {
  $j = (& gh api copilot_internal/user 2>$null | Out-String) | ConvertFrom-Json
  $rs = $null; if ($j.quota_reset_date_utc) { $rs = ([DateTimeOffset]::Parse($j.quota_reset_date_utc)).ToUnixTimeSeconds() }
  $rows = foreach ($p in @(@('premium_interactions', 'Premium'), @('chat', 'Chat'), @('completions', 'Code'))) {
    $q = $j.quota_snapshots.($p[0])
    if ($q -and -not $q.unlimited -and $null -ne $q.percent_remaining) { @{ label = $p[1]; left = [double]$q.percent_remaining; resets_at = $rs } }
  }
  Save-Usage 'copilot' $rows
} catch { }

# Antigravity: its running language server's quota summary (the same call as its own quota page).
# The port and CSRF token come from the newest hub file whose process is still alive.
try {
  $hub = Get-ChildItem (Join-Path $env:USERPROFILE '.gemini\antigravity\daemon') -Filter 'hub_*.json' | Sort-Object LastWriteTime -Descending |
    ForEach-Object { Get-Content $_.FullName -Raw | ConvertFrom-Json } | Where-Object { Get-Process -Id $_.pid -ErrorAction SilentlyContinue } | Select-Object -First 1
  if ($hub) {
    $r = Invoke-RestMethod -Method Post -Uri "http://127.0.0.1:$($hub.httpPort)/exa.language_server_pb.LanguageServerService/RetrieveUserQuotaSummary" `
      -Headers @{ 'x-codeium-csrf-token' = $hub.csrfToken } -ContentType 'application/json' -Body '{}' -TimeoutSec 5
    $rows = foreach ($g in @($r.response.groups)) { foreach ($b in @($g.buckets)) {
      if ($b.displayName -and -not $b.disabled) {
        $lb = [string]$b.displayName; if ($lb.Length -gt 11) { $lb = $lb.Substring(0, 10) + [char]0x2026 }   # the label column is narrow
        @{ label = $lb; left = 100 * [double]$(if ($null -ne $b.remainingFraction) { $b.remainingFraction } else { 0 }); note = [string]$b.description } } } }
    Save-Usage 'antigravity' $rows
  }
} catch { }
