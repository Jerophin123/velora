# OAuth registration

Browser sign-in for Google and Microsoft needs an application registration that only the publisher of
VELORA can make. It decides whose name people see when they sign in. Until then, builds leave the
button out. Nothing is simulated.

## Google

1. In the [Google Cloud console](https://console.cloud.google.com/), create a project and enable the
   Gmail API.
2. Configure the consent screen with the scope `https://mail.google.com/`.
3. Create an OAuth client of type **Desktop app**.
4. For public use, Google must verify the application. This scope is *restricted*, so it also needs a
   yearly security assessment. Until then, only listed test users can sign in.

## Microsoft

1. In [Microsoft Entra](https://entra.microsoft.com/), register an application for accounts in any
   organisation and personal accounts.
2. Add the platform **Mobile and desktop applications** with the redirect address `http://localhost`.
   Microsoft ignores the port of a `localhost` redirect, so VELORA sends `http://localhost:<port>/`
   and listens on both `127.0.0.1` and `::1`.
3. Add the delegated permissions `IMAP.AccessAsUser.All`, `SMTP.Send` and `offline_access`.
4. No secret is needed. Some organisations require their administrator's consent.

## Give the registration to VELORA

Either at build time:

```sh
VELORA_GOOGLE_CLIENT_ID=… VELORA_GOOGLE_CLIENT_SECRET=… VELORA_MICROSOFT_CLIENT_ID=… pnpm tauri build
```

Or, to try it without building, in `oauth-clients.json` in the
[data folder](../architecture/application-lifecycle.md#files). It wins over the build:

```json
{
  "google": { "clientId": "…", "clientSecret": "…" },
  "microsoft": { "clientId": "…" }
}
```

Never commit either. Google treats the secret of a desktop client as public, because anyone can read
it from the program; the protection comes from PKCE and the redirect to this computer.

## How it works

Authorization code with PKCE in the system browser (RFC 8252). VELORA listens on a random port of
`127.0.0.1` for the answer (for Microsoft also `::1`, behind the name `localhost`) and checks
`state`. The tokens go straight from Rust to the system's
credential store; the interface only ever holds a random id of the sign-in. Access tokens are renewed
shortly before they expire. If a provider ends the session, the account asks to sign in again.
