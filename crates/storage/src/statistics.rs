//! Counts what was received and sent.

use std::collections::HashMap;

use sqlx::FromRow;
use velora_domain::{
    Address, Category, CategoryCount, MailStatistics, SenderCount, StatisticsRequest,
};

use crate::{Database, Result, decode};

const SENDERS: usize = 6;

#[derive(FromRow)]
struct Row {
    received_at: i64,
    own: bool,
    category: Option<String>,
    from_name: String,
    from_email: String,
}

impl Database {
    pub async fn statistics(&self, request: &StatisticsRequest) -> Result<MailStatistics> {
        let days = &request.days;
        let mut counted = MailStatistics {
            received: vec![0; days.len().saturating_sub(1)],
            sent: vec![0; days.len().saturating_sub(1)],
            categories: Vec::new(),
            senders: Vec::new(),
        };
        let (Some(first), Some(last)) = (days.first(), days.last()) else { return Ok(counted) };
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT m.received_at, m.category, m.from_name, m.from_email,
                 lower(m.from_email) IN (SELECT lower(email) FROM identities) AS own
             FROM messages m
             WHERE m.received_at >= ? AND m.received_at < ?
               AND NOT EXISTS (SELECT 1 FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id
                   WHERE l.message_id = m.id AND b.role IN ('junk', 'trash', 'drafts'))
             ORDER BY m.received_at DESC",
        )
        .bind(first)
        .bind(last)
        .fetch_all(self.reader())
        .await?;

        let mut categories: HashMap<Category, u32> = HashMap::new();
        let mut senders: HashMap<String, SenderCount> = HashMap::new();
        for row in rows {
            let day = days.partition_point(|start| *start <= row.received_at).saturating_sub(1);
            let side = if row.own { &mut counted.sent } else { &mut counted.received };
            if let Some(count) = side.get_mut(day) {
                *count += 1;
            }
            if row.own || row.received_at < request.since {
                continue;
            }
            if let Some(category) = &row.category {
                *categories.entry(decode(category, Category::parse)?).or_default() += 1;
            }
            // The newest message comes first, so a sender has the name they use now.
            senders
                .entry(row.from_email.to_lowercase())
                .or_insert_with(|| SenderCount {
                    sender: Address::new(row.from_name, row.from_email),
                    count: 0,
                })
                .count += 1;
        }
        counted.categories = categories
            .into_iter()
            .map(|(category, count)| CategoryCount { category, count })
            .collect();
        counted.categories.sort_by_key(|c| (std::cmp::Reverse(c.count), c.category.as_str()));
        counted.senders = senders.into_values().collect();
        counted.senders.sort_by(|a, b| {
            b.count.cmp(&a.count).then_with(|| a.sender.email.cmp(&b.sender.email))
        });
        counted.senders.truncate(SENDERS);
        Ok(counted)
    }
}
