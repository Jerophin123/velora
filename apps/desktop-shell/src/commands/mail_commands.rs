use velora_app_core::{
    keys::KeyInfo,
    mail::{ActionResult, MessageAction},
    maintenance::StorageReport,
    reading::OpenMessage,
};
use velora_domain::{
    AccountId, Address, Contact, ContactId, IdentityId, Label, LabelId, ListRequest, Mailbox,
    MailboxId, MessageId, MessagePage, MessageSummary, Rule, RuleId,
};

mail_commands! {
    mailboxes_list() -> Vec<Mailbox> = |mail| mail.mailboxes();
    mailbox_create(account: AccountId, name: String) -> () = |mail| mail.mailbox_create(&account, &name);
    mailbox_rename(id: MailboxId, name: String) -> () = |mail| mail.mailbox_rename(&id, &name);
    mailbox_delete(id: MailboxId) -> () = |mail| mail.mailbox_delete(&id);
    mailbox_mark_read(id: MailboxId) -> u32 = |mail| mail.mailbox_mark_read(&id);
    mailbox_empty(id: MailboxId) -> u32 = |mail| mail.mailbox_empty(&id);

    messages_list(request: ListRequest) -> MessagePage = |mail| mail.messages_list(request);
    conversation_get(id: MessageId) -> Vec<MessageSummary> = |mail| mail.conversation(&id);
    message_open(id: MessageId) -> OpenMessage = |mail| mail.message_open(&id);
    message_fetch(id: MessageId) -> () = |mail| mail.message_fetch(&id);
    message_headers(id: MessageId) -> String = |mail| mail.message_headers(&id);
    messages_act(ids: Vec<MessageId>, action: MessageAction, from: Option<MailboxId>) -> ActionResult =
        |mail| mail.messages_act(&ids, &action, from.as_ref());
    sender_trust(email: String, trusted: bool) -> () = |mail| mail.sender_trust(&email, trusted);
    senders_trusted() -> Vec<String> = |mail| mail.senders_trusted();

    labels_list() -> Vec<Label> = |mail| mail.labels();
    label_create(name: String) -> Label = |mail| mail.label_create(&name);
    label_rename(id: LabelId, name: String) -> () = |mail| mail.label_rename(&id, &name);
    label_delete(id: LabelId) -> () = |mail| mail.label_delete(&id);
    rules_list() -> Vec<Rule> = |mail| mail.rules();
    rule_save(rule: Rule) -> () = |mail| mail.rule_save(rule);
    rule_delete(id: RuleId) -> () = |mail| mail.rule_delete(&id);
    contacts_list(search: String) -> Vec<Contact> = |mail| mail.contacts(&search);
    contact_save(contact: Contact) -> () = |mail| mail.contact_save(contact);
    contact_delete(id: ContactId) -> () = |mail| mail.contact_delete(&id);
    addresses_suggest(typed: String) -> Vec<Address> = |mail| mail.addresses_suggest(&typed);

    keys_list() -> Vec<KeyInfo> = |mail| mail.keys();
    key_generate(identity: IdentityId) -> () = |mail| mail.key_generate(&identity);
    key_delete(fingerprint: String) -> () = |mail| mail.key_delete(&fingerprint);

    storage_report() -> StorageReport = |mail| mail.storage_report();
    refused_clear() -> () = |mail| mail.refused_clear();
    integrity_check() -> Vec<String> = |mail| mail.integrity_check();
}
