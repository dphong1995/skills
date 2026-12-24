#!/bin/bash
# Creates the self-signed code signing identity that `cargo xtask bundle` uses, so the Accessibility
# grant survives rebuilds. Run it once, by hand: macOS may ask for the login keychain password.
set -euo pipefail
NAME="ClaudeSessions Local Signing"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

umask 077
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# Signs a throwaway binary, so a key that codesign cannot use shows up here and not in a build.
trial() {
    cp /usr/bin/true "$tmp/true"
    codesign --force -s "$NAME" "$tmp/true"
}

# Listed without -v: an untrusted self-signed identity is not a "valid" one.
listing="$(security find-identity -p codesigning)"
if [[ "$listing" == *"\"$NAME\""* ]]; then
    trial
    echo "signing.sh: nothing to do, the identity exists: $NAME"
    exit 0
fi

cat > "$tmp/cert.cnf" <<EOF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
EOF

# /usr/bin/openssl (LibreSSL): its default PKCS#12 encryption is one `security` can import.
/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$tmp/cert.cnf" \
    -keyout "$tmp/key.pem" -out "$tmp/cert.pem" 2>/dev/null
pass="$(/usr/bin/openssl rand -hex 16)"
P12_PASS="$pass" /usr/bin/openssl pkcs12 -export -name "$NAME" -inkey "$tmp/key.pem" -in "$tmp/cert.pem" \
    -out "$tmp/identity.p12" -passout env:P12_PASS
security import "$tmp/identity.p12" -k "$KEYCHAIN" -f pkcs12 -P "$pass" -T /usr/bin/codesign

trial
echo "$NAME"
