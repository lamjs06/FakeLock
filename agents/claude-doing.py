# Claude Code PreToolUse hook: writes a short "what it's doing" line for the FakeLock notch (agents/claude.doing)
import json, os, sys
try:
    d = json.load(sys.stdin)
except Exception:
    sys.exit(0)
t = d.get('tool_name', ''); i = d.get('tool_input') or {}
f = os.path.basename(str(i.get('file_path') or i.get('notebook_path') or i.get('path') or ''))
if t in ('Bash', 'PowerShell'):
    s = i.get('description') or 'Running a command'
elif t in ('Edit', 'MultiEdit', 'NotebookEdit'):
    s = 'Editing ' + f
elif t == 'Write':
    s = 'Writing ' + f
elif t == 'Read':
    s = 'Reading ' + f
elif t == 'Glob':
    s = 'Finding ' + str(i.get('pattern', ''))[:30]
elif t == 'Grep':
    # the regex itself reads as noise ("^  <Grid|^"): say where it searches instead
    s = 'Searching ' + (f or str(i.get('glob') or i.get('type') or 'the code'))
elif t in ('WebSearch', 'WebFetch'):
    s = 'Searching the web'
elif t == 'Agent':
    s = i.get('description') or 'Running an agent'
elif t.startswith('mcp__') or not t:
    sys.exit(0)   # app plumbing (plans, browser...): keep the last line
else:
    s = t
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'claude.doing'), 'w', encoding='utf-8') as o:
    o.write(s.strip()[:80])
