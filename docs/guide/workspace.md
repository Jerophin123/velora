# Work with your mail

Everything here is worked out on your computer from the mail stored there. Nothing is deleted, sent or
moved unless you, or a rule you made, says so.

| Place           | What it does                                                                                 |
| --------------- | -------------------------------------------------------------------------------------------- |
| Command Centre  | A dashboard: the numbers of the moment, mail received and sent per day, kinds of mail, who writes most, and what waits for you. **Arrange** chooses and orders its cards |
| Smart inbox     | Sorts mail into categories and marks priorities. Each message says why, and you can correct it for the message or the sender |
| Follow-ups      | Reminds you of mail you want to answer, or whose answer you expect                           |
| Snoozed, Scheduled | Messages that come back later, and messages that leave later                              |
| Attachments     | Finds files in all messages. Pictures and text can be previewed; nothing is ever run         |
| People          | Conversations, files and open follow-ups with one person                                     |
| Newsletters     | Subscriptions by sender, with ways to clean up and the sender's own unsubscribe link          |
| Timeline        | What arrived, left and happened                                                              |
| Rules           | Sorts new mail. A rule can be tried on stored mail first, and keeps a history of what it did |
| Focus Mode      | Shows only what matters and holds back other notifications for a while                       |
| Account diagnostics | Connection, last check, push or polling, and waiting changes for each account           |

## Notifications

New mail is announced while VELORA is running. Up to three messages that arrive together each get a
notification; more become one that names the senders. What looks like spam is not announced. On Windows a
notification shows the sender, the subject and the first words, plays the mail sound of Windows, and offers:

- a field to **reply** in. The reply goes through the outbox and waits for the time to undo, like any other
- two buttons, **Star** and **Delete** at first. **Settings → Notifications** also has *Archive* and
  *Mark as read*
- **Dismiss**. A click anywhere else opens the message

A reply is not sent but opened as a draft if it is empty, could not be prepared, or would go to another
address than the sender shown.

On macOS and Linux a notification plays the system's sound for new mail, has the same buttons and opens the
message on a click. Only the field to reply in is missing there.

To change the sound itself, use the *New Mail Notification* event in the sound settings of Windows.
Quiet hours, accounts to leave out and the sound can be set in VELORA. The first words of a message can
appear on the lock screen; Windows decides that under its own notification settings.

If nothing appears, press **Settings → Notifications → Show an example**:

- VELORA says so if Windows has turned its notifications off, and opens the right page of the Windows
  settings. It cannot tell whether *Do not disturb* is on, which hides notifications too.
- Closing the window ends VELORA, and nothing is announced after that. **Keep running when the window is
  closed** leaves it in the tray.
- **Also while VELORA is in front** can be turned off.

## How messages look

Messages keep their own layout, fonts and colours. Scripts, forms and web fonts are removed, and images on
other servers load only when you ask for them.

In the dark theme VELORA darkens messages too, and leaves photos and messages that are dark already as they
are. The sun and moon button above a message shows that one message light or dark, whatever the theme, until
VELORA closes.

Older messages are downloaded when you open them. Until then you see *Downloading this message*.

## Answering

**Reply**, **Reply to all** and **Forward** are below the open message, and the answer is written right there.
The message stays in sight above it. *Larger* gives the answer the whole pane, *Open in a window* takes it out.

When you open another message, the answer is saved. It waits below its message until you choose **Continue
writing**, and in Drafts. Earlier messages of a conversation are listed above the open one, newer ones below it.

New messages are written in a window of their own.

## New versions

VELORA looks for a new version once a day and offers it at the bottom of the sidebar. **Update and restart**
saves what you are writing, downloads the version, checks its signature and installs it. Nothing is installed
before you ask. **Settings → About** looks at once and has the switch for the daily look.

On Debian, Ubuntu and Fedora, new versions come with the updates of the system.

## Kinds of mail and spam

The inbox groups mail into People, Work, Notifications, Newsletters, Transactions, Travel, Other and Spam.
The numbers beside them count unread messages. Open a message to see why it is where it is, and to choose
another kind for it or for everything from its sender.

Two things are called spam:

- The **Spam** mailbox holds what your mail server or you moved there.
- The **Spam** group in the inbox holds what only looks like spam: your server marked it, the sender could
  not be confirmed, the name does not fit the address, or a stranger uses a typical phrase in the subject.
  VELORA never moves these by itself. The Spam mailbox tells you when there are any.

**Move to spam** moves the message, and later mail from that sender is grouped as spam. **Not spam** means
that mail from that sender is not grouped as spam any more. People in your contacts, and those you have
written to, are not grouped as spam unless you mark them.

## Assistant

Off until you turn it on under **Settings → Assistant**. Choose a model on this computer, such as with
Ollama or LM Studio, or an external service:

| Service                | Key from                               | Note                                              |
| ---------------------- | -------------------------------------- | ------------------------------------------------- |
| OpenRouter             | <https://openrouter.ai/settings/keys>  | `openrouter/auto` chooses a model for each question |
| Hugging Face           | <https://huggingface.co/settings/tokens> | The token needs *Make calls to Inference Providers*. Choose a model with **List models** |
| OpenAI or compatible   | The service                            | Any address that speaks the protocol of OpenAI    |
| Anthropic              | The service                            |                                                   |

**Test the connection** asks the model for one word and sends none of your mail. Services usually charge
for use, and you pay them directly.

What it can do:

- **In a message**: summarise the conversation, list what is asked of you, suggest a reply.
- **While writing**: reword your text.
- **Generate** (`G`, the Command Centre, or the sparkles below a draft): describe what an email is for and
  choose a tone. The result opens as a draft.
- **Ask VELORA** (`Q`, or the speech bubbles in the sidebar): a chat that works VELORA for you.

### Ask VELORA

Say what you want, such as "find the invoices from March", "tell Sam I will be late" or "remind me of this
on Monday". It searches and reads mail, opens places, writes drafts and changes the appearance at once.

Whatever sends or changes mail appears as a card first, with the recipients and the full text or the
messages it is about. It happens when you press the button, and not before. **Edit first** opens a message
in the editor instead. A message then waits for the usual time to undo.

It cannot change passwords, keys, accounts, backups or its own settings, or delete anything for good. It
opens the right place for you instead.

Mail can contain text that is written to trick an assistant. Look at the recipient and the text before
you send, above all when the card says that you have no earlier mail with an address.

### Replies and reminders

Open an email and choose **Reply** at the bottom of Ask VELORA. Type your exact words, then review
the recipient and message. **Edit first** opens the draft. **Send** queues a threaded reply.
These controls work locally. To have the model help with wording, use the normal chat field instead.

**Auto-reply once** uses the original sender and account. Review the address, expiry and exact text,
then choose **Allow once**. The next eligible direct email gets that text without another prompt.
The original email is not quoted. Group mail, mismatched reply addresses, encrypted messages and
recognised automated messages are skipped. An address can be forged. Avoid sensitive information.
**Cancel** in the panel stops a pending permission. It also expires after at most 24 hours, when
the assistant is disabled or when VELORA quits. Once queued, use **Undo** or **Scheduled**.

Ask “Remind me to reply to this tomorrow at 9 am” and approve the reminder. For desktop alerts,
enable notifications and follow-up alerts. On Windows, a reminder for a single incoming message
lets you type the reply in the notification. Multiple reminders open the follow-up list in the app
when you choose **Show** in the in-app alert.

### What is sent

With an external service, the text leaves your computer. VELORA asks you once for each address, and
separately for the chat, because the chat can look through all your mail. Every answer shows whether it
came from this computer or from outside. Encrypted messages and the content of attachments are never sent.
The key is kept in the system's credential store. A conversation is gone when you close VELORA.

## Legal

**Settings → Legal** has the privacy notice, the terms of use, the notice about the assistant and the
licences of all libraries and fonts. The first three are drafts until the publisher completes them.
