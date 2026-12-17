#!/bin/bash
set -e
cd ~/entralith
cat > .gitignore << 'G'
target/
__pycache__/
*.pyc
*.db
*.audit.log
*.log
backup/
logs/
outbox/
archive_local/
local_data/
out*.txt
.env
*.o
*.a
*.so
*.rlib
*.rmeta
*.d
*.bin
*.sha256
*.timestamp
*.bak
*.bak2
*.bak3
*.bak4
*.chain
*.expr
G
git rm -r --cached target __pycache__ backup logs outbox archive_local local_data 2>/dev/null || true
git ls-files | grep -E '\.(db|log|pyc|o|a|so|rlib|rmeta|d|bin|sha256|timestamp|bak[0-9]?|chain|expr)$|out.*\.txt$|^\.env$' | xargs -r git rm --cached || true
git ls-files | grep -E '^(fix_|debug|convert_|check_logs|save_log|wire_cli|harden|launch_polish|diag_cli)' | xargs -r git rm --cached || true
git add .gitignore
git add -A
git status --short | head -n 80
git commit -m "remove junk, add gitignore"
git push
echo "FIX OK, junk local only now"
git ls-files | head -n 100
