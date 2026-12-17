//! Counts of stored mail for the Command Centre.

use crate::{Address, Category};

entity! {
    /// Days as the person has them, because only the interface knows where midnight is.
    #[derive(Eq)]
    pub struct StatisticsRequest {
        /// The start of each day, the earliest first, and the end of the last one.
        pub days: Vec<i64>,
        /// Categories and senders are counted from here on.
        pub since: i64,
    }
}

entity! {
    #[derive(Eq)]
    pub struct InboxKind {
        pub category: Category,
        pub total: u32,
        pub unread: u32,
    }
}

entity! {
    #[derive(Eq)]
    pub struct CategoryCount {
        pub category: Category,
        pub count: u32,
    }
}

entity! {
    #[derive(Eq)]
    pub struct SenderCount {
        pub sender: Address,
        pub count: u32,
    }
}

entity! {
    /// Without spam, trash and drafts.
    #[derive(Eq)]
    pub struct MailStatistics {
        /// One number for each day.
        pub received: Vec<u32>,
        pub sent: Vec<u32>,
        /// The largest first.
        pub categories: Vec<CategoryCount>,
        pub senders: Vec<SenderCount>,
    }
}
