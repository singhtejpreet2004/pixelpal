# Releasing — building, signing and shipping a build

For whoever cuts the builds. If you just want to *run* PixelPal, see
[`SETUP.md`](../SETUP.md).

## The short version

```bash
pnpm build
```

Produces, in `target/release/bundle/`:

```
macos/PixelPal.app
dmg/PixelPal_0.1.0_aarch64.dmg     <- the shareable file
```

Roughly 3.2 MB, signed, ready to send.

---

## What `pnpm build` actually does, and why

```
node scripts/stage-sidecars.mjs && tauri build
```

The staging step is not optional, and the ordering is load-bearing.

### PixelPal is three binaries, not one

| Binary | Why it must be inside the `.app` |
|---|---|
| `pixelpal` | the app itself |
| `pixelpal-emit` | the hook shim; onboarding copies it to `~/.pixelpal/bin` |
| `pixelpal-mcp` | the MCP server; onboarding registers it with Claude Code |

Onboarding installs the latter two **from next to the running executable**. A
bundle missing them builds cleanly, launches cleanly, looks perfect — and then
fails quest 1 with *"could not find pixelpal-emit next to PixelPal"* on somebody
else's machine, after they have already granted permissions. That is the worst
possible place to discover it, which is why staging is wired into `pnpm build`
rather than left as a step to remember.

### Why the staging script builds only the CLI crates

`scripts/stage-sidecars.mjs` runs `cargo build --release -p pixelpal-emit -p
pixelpal-mcp` — deliberately **not** `--workspace`.

`tauri-build` validates that every declared sidecar exists *while it compiles
the app*. Building the app in the same pass fails with `resource path
binaries/pixelpal-emit-aarch64-apple-darwin doesn't exist`, because the staging
has not happened yet. So: CLI crates first, then `tauri build` compiles the app
and bundles the staged sidecars alongside it.

Tauri requires sidecars to carry the target triple in their filename
(`pixelpal-emit-aarch64-apple-darwin`) and strips it when bundling, so they land
in `Contents/MacOS/` under their plain names. `src-tauri/binaries/` is generated
output and is gitignored.

---

## Signing

### Why bother without a paid Apple account

Notarization needs a $99/year Apple Developer membership, and without it macOS
will always warn on first open. Signing is still worth doing, for a reason that
has nothing to do with that warning:

**macOS ties Accessibility and Input Monitoring grants to the code signature.**
An unsigned or ad-hoc-signed app gets a fresh identity on every rebuild, so
every update you ship makes people re-grant the two scariest permissions.
Quest 3 is already the one users hesitate over; asking again each release is how
you lose them. A stable self-signed identity keeps those grants across rebuilds.

### Creating the certificate (free, once)

Via Keychain Access: **Certificate Assistant → Create a Certificate** → name it
`PixelPal Dev`, type **Code Signing**.

Or from the terminal:

```bash
cat > cert.cnf <<'EOF'
[req]
distinguished_name = dn
x509_extensions = v3
prompt = no
[dn]
CN = PixelPal Dev
O = PixelPal
[v3]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = critical,codeSigning
EOF

openssl req -x509 -newkey rsa:2048 -keyout key.pem -out cert.pem \
  -days 3650 -nodes -config cert.cnf

# Legacy PKCS12 algorithms — macOS `security` cannot read OpenSSL 3's defaults
# and fails with "MAC verification failed during PKCS12 import".
openssl pkcs12 -export -out cert.p12 -inkey key.pem -in cert.pem \
  -name "PixelPal Dev" -certpbe PBE-SHA1-3DES -keypbe PBE-SHA1-3DES \
  -macalg sha1 -passout pass:CHOOSE_ONE

security import cert.p12 -k ~/Library/Keychains/login.keychain-db \
  -P CHOOSE_ONE -T /usr/bin/codesign

# Trust it for code signing. Needs an admin password.
sudo security add-trusted-cert -d -r trustRoot -p codeSign \
  -k /Library/Keychains/System.keychain cert.pem
```

Confirm it worked:

```bash
security find-identity -v -p codesigning     # should list "PixelPal Dev"
```

Until the trust step runs, the identity exists but shows
`CSSMERR_TP_NOT_TRUSTED` and signing will fail.

The identity name is wired into `src-tauri/tauri.conf.json` as
`bundle.macOS.signingIdentity`. Keep the certificate — regenerating it produces
a *different* identity, which resets everyone's permissions.

### Verifying a build before you send it

Never ship a bundle you have not opened. Mount it and look:

```bash
DMG=target/release/bundle/dmg/PixelPal_0.1.0_aarch64.dmg
hdiutil attach "$DMG" -nobrowse -mountpoint /tmp/ppcheck

ls /tmp/ppcheck/PixelPal.app/Contents/MacOS/      # all THREE binaries
codesign --verify --deep --strict /tmp/ppcheck/PixelPal.app
plutil -extract LSUIElement raw /tmp/ppcheck/PixelPal.app/Contents/Info.plist

hdiutil detach /tmp/ppcheck
```

You want three binaries, a signature that "satisfies its Designated
Requirement", and `LSUIElement = true` (no dock icon).

---

## Known limits

- **Apple Silicon only.** `pnpm build` targets the host architecture. Intel
  users should build from source. A universal binary needs
  `rustup target add x86_64-apple-darwin` and `tauri build --target
  universal-apple-darwin`, with both sidecars staged for both triples.
- **Not notarized.** First open needs right-click → Open. Unavoidable without
  the paid membership.
- **No CI yet.** Builds are local. GitHub Actions is outstanding M8 work.

---

## Troubleshooting the build

**`resource path binaries/… doesn't exist`**
The sidecars were not staged, or `stage-sidecars.mjs` tried to build the app in
the same pass. Run `pnpm sidecars` and look for the staged files in
`src-tauri/binaries/`.

**`failed to run bundle_dmg.sh`**
Almost always a disk image left mounted by an interrupted build. Check
`ls /Volumes/` for a stray `dmg.XXXXXX`, then:

```bash
hdiutil detach /Volumes/dmg.XXXXXX -force
rm -f target/release/bundle/macos/rw.*.dmg
```

**`Warn skipping app notarization`**
Expected. Notarization needs the paid membership and the `APPLE_ID` /
`APPLE_PASSWORD` / `APPLE_TEAM_ID` environment variables.

**Signing fails with "no identity found"**
The certificate is missing or untrusted. See the trust step above.
