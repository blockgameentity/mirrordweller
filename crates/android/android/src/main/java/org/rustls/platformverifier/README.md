# TLS certificates on Android

`CertificateVerifier.kt` comes from
[rustls-platform-verifier](https://github.com/rustls/rustls-platform-verifier) 0.7.1
(`android/rustls-platform-verifier/src/main/java/org/rustls/platformverifier/`), under the MIT
licence in `LICENSE-MIT`. `reqwest` checks server certificates through that crate, which on Android
calls this class. It is published for Gradle only, and this app is packaged without Gradle, so the
source is compiled with the rest of the Kotlin. `BuildConfig.kt` stands in for a generated file.

Two changes, both marked `Local patch`, concern whether the server's certificate was revoked:

1. Only `UNDETERMINED_REVOCATION_STATUS` is let through, with a warning. `REVOKED` is refused as
   revoked, and any other reason as an unknown certificate. Upstream calls every failure revoked.
2. Without a stapled OCSP answer the revocation list is asked before OCSP. A certificate that names
   no OCSP server, as all of Let's Encrypt's since 2025, otherwise fails with a hard error whenever
   the list cannot be fetched.

The chain, trust anchors, dates and host names are checked as upstream does. When `Cargo.lock`
moves `rustls-platform-verifier`, take the file from the matching tag again and repeat the patches.
