#!/bin/bash
set -e
cd ~/entralith
mkdir -p backup
cat > run_secure.sh << 'SECUREEOF'
#!/bin/bash
set -e
cd ~/entralith
F=${1:-./examples/gpl/technical/usage_to_billing.entl}
if [ -z "$ENTRALITH_TOKEN" ]; then
  echo "WARN: ENTRALITH_TOKEN not set, demo token"
  export ENTRALITH_TOKEN="TOKEN-123"
fi
cargo run -- run "$F"
A="$F.audit.log"
python3 tools/stone_ledger.py seal "$A"
python3 tools/stone_ledger.py verify "$A"
TS=$(date +%Y%m%d_%H%M%S)
BASE=$(basename "$F")
cp "$A" "backup/${TS}_${BASE}.audit.log"
ls -t backup/*.audit.log | tail -n +6 | xargs -r rm --
echo "secure run ok, backup saved"
SECUREEOF
chmod +x run_secure.sh
./run_secure.sh ./examples/gpl/technical/usage_to_billing.entl
