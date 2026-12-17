use crate::ValidationError;

entity! {
    /// A name and email address. The name is empty when there is none.
    #[derive(Default, Eq, Hash)]
    pub struct Address {
        pub name: String,
        pub email: String,
    }
}

impl Address {
    pub fn new(name: impl Into<String>, email: impl Into<String>) -> Self {
        Self { name: name.into(), email: email.into() }
    }

    /// Checks what a mail server would reject outright. Internationalised addresses are allowed.
    pub fn validate(&self) -> Result<(), ValidationError> {
        let valid = self.email.rsplit_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && local.len() <= 64
                && !domain.is_empty()
                && domain.len() <= 253
                && !domain.starts_with(['.', '-'])
                && !domain.ends_with(['.', '-'])
                && !domain.contains("..")
        }) && !self
            .email
            .contains(|c: char| c.is_whitespace() || c.is_control() || "<>(),;:\\\"[]".contains(c));
        if !valid {
            return Err(ValidationError::Address(self.email.clone()));
        }
        if self.name.contains(char::is_control) {
            return Err(ValidationError::ControlCharacter("name"));
        }
        Ok(())
    }

    pub fn domain(&self) -> &str {
        self.email.rsplit_once('@').map_or("", |(_, domain)| domain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_real_addresses_and_rejects_header_injection() {
        for good in ["a@b.co", "first.last+tag@sub.example", "用户@例え.jp", "o'neil@x.example"]
        {
            assert!(Address::new("", good).validate().is_ok(), "{good}");
        }
        for bad in [
            "",
            "a",
            "@b.co",
            "a@",
            "a b@c.co",
            "a@b.co\r\nBcc: x@y.z",
            "a@.co",
            "a@b..co",
            "<a@b.co>",
        ] {
            assert!(Address::new("", bad).validate().is_err(), "{bad}");
        }
        assert!(Address::new("Evil\r\nBcc: x@y.z", "a@b.co").validate().is_err());
    }
}
