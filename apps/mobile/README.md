# Salokino Android remote

See the [Android setup, emulator, and test instructions](../../README.md#android-app).

## Production APK signing

The release maintainer manages the Salokino Android signing key, its backup,
and CI access. Use the same key for each release so users can install updates
over an existing production installation.

### Create and back up the key once

Before the first release, run these commands in Bash on the maintainer’s machine
with the JDK’s `keytool` on the path. Enter a strong password at the prompt.

```bash
umask 077
mkdir -p "$HOME/.salokino/signing"
keystore="$HOME/.salokino/signing/android-release.p12"
keytool -genkeypair -storetype PKCS12 -keystore "$keystore" -alias salokino-release \
  -keyalg RSA -keysize 3072 -validity 10000 -dname "CN=Salokino Android Release"
keytool -list -v -keystore "$keystore" -alias salokino-release
```

Record the certificate’s `SHA256` fingerprint from the last command. Back up
the keystore in encrypted, team-controlled storage and save its password in the
team password manager. Limit access to authorized release maintainers. During
handover, check that the incoming maintainer can open the backup with the saved
password and read the same fingerprint.

### Configure GitHub Actions

In the Salokino repository, open **Settings → Environments** and create
`android-release`. Under **Deployment branches and tags**, choose **Selected
branches and tags** and add a tag rule for `v*`. Restrict creation of release
tags to authorized maintainers through the repository’s tag ruleset.

In the same Bash session, use an authenticated GitHub CLI to store the keystore
as an environment secret.

```bash
base64 < "$keystore" | gh secret set ANDROID_KEYSTORE_BASE64 \
  --repo salokino-app/Salokino --env android-release
```

In the `android-release` environment, add three more secrets and one variable.

| Setting | Name | Value |
| --- | --- | --- |
| Secret | `ANDROID_KEYSTORE_PASSWORD` | Password entered at key generation |
| Secret | `ANDROID_KEY_ALIAS` | `salokino-release` |
| Secret | `ANDROID_KEY_PASSWORD` | Same password for the PKCS12 key created above |
| Variable | `ANDROID_CERT_SHA256` | SHA-256 fingerprint recorded from the local certificate, with or without colons |

### Retrieve the verified APK

Pushing a `v*` tag starts the Android release job. It decodes the keystore into
a temporary file on the runner, signs the APK, and removes that file when the
build step exits. Before upload, it verifies the APK signature and checks that
the sole signer matches `ANDROID_CERT_SHA256`.

Open **Actions → Android release APK**, select the successful run for the
release tag, and download **salokino-android-release** under **Artifacts**.
Use the enclosed `app-release.apk` for distribution.
See the [Android release workflow](../../.github/workflows/android-release.yml).
