# Troubleshooting

| You see                                     | Try                                                                                         |
| ------------------------------------------- | ------------------------------------------------------------------------------------------- |
| The server rejected the sign-in             | Google, Yahoo and Fastmail want an app password, not your normal one. For others, check the user name under Server settings |
| The certificate is not valid                | The server name may not match its certificate; use the name your provider documents. VELORA does not skip this check |
| The connection could not be made            | Check server, port and security. Some networks block port 465; try 587 with STARTTLS          |
| No browser sign-in for Google or Microsoft  | This build has no [registration](../development/oauth.md) for it                              |
| Sign in again                               | The password changed or the provider ended the session. Use the button in the message         |
| "It may have been sent" on a message        | The connection broke after the message was handed over. Look in Sent, or ask the recipient, before you send again |
| New mail arrives late                       | The server has no push (IDLE). VELORA then looks every two minutes; POP3 every five            |
| Old messages have no preview                | Bodies are downloaded for the last 90 days. Others load when opened; change this per account   |
| Search misses words in old messages         | The same reason. Subject, sender and recipients are always searchable                         |
| A change is refused                         | **Settings → Storage and backup** lists changes that the server did not accept                |
| The credential store is not available (Linux) | Install and unlock a Secret Service such as GNOME Keyring or KWallet                        |

**Test connection** under Settings → Accounts signs in to both servers and reports each.

## Logs

Daily files in `logs/` in the [data folder](../architecture/application-lifecycle.md#files), seven kept.
They contain no passwords, tokens, addresses, subjects or message text. Server host names and the
server's own error messages can appear. For more detail, start VELORA with `VELORA_LOG=velora=debug`.
