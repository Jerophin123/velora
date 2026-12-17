# 7. OpenPGP yes, S/MIME not yet

**Status:** accepted, may be revisited

**OpenPGP** uses [rPGP](https://github.com/rpgp/rpgp): maintained, written in Rust, independently
audited and used by Delta Chat. VELORA creates Curve25519 keys and accepts RSA and NIST keys that people
import.

**S/MIME** needs CMS signing and encryption and, above all, correct certificate validation: chains,
purposes, revocation and the trust store of each system. The Rust crates for CMS are still building
blocks without an audited, complete S/MIME implementation. Writing the missing part ourselves would be
the custom cryptography that we have ruled out, and a wrong "valid signature" is worse than none.

**Decision:** VELORA recognises S/MIME messages and says that it cannot open or verify them.

Reconsider it when a maintained library covers validation, or by using the system's own interfaces
(CryptoAPI, Security.framework), which would leave Linux to a third way.
