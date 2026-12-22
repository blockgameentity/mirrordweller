//! "Mark all as read": the unseen notifications and the dots in the sections.

use rune::Tx;
use vrcx_0_application::social::{NotificationMarkSeenBatchInput, NotificationMarkSeenBatchItem};
use vrcx_0_contracts::notifications::NotificationListQueryInput;

use crate::state::State;

pub(in crate::shell) fn mark_all_read(s: &mut State, _tx: &mut Tx) {
    s.notified_keys.clear();
    let Some(user_id) = s.store.session.as_ref().map(|session| session.user_id.clone()) else {
        return;
    };
    s.backend.call(
        "app__notification_mark_seen_batch",
        move |host| async move {
            let query = NotificationListQueryInput {
                user_id,
                search: String::new(),
                filters: Vec::new(),
                per_table_limit: 500,
                limit: 1000,
                include_unseen: true,
            };
            let items: Vec<_> = host
                .local_data()
                .notification_list_query(query)
                .map_err(|e| e.to_string())?
                .into_iter()
                .filter(|row| !row.seen && !row.expired)
                .map(|row| NotificationMarkSeenBatchItem {
                    id: row.id,
                    version: row.version.max(1),
                    notification_type: row.r#type,
                })
                .collect();
            if !items.is_empty() {
                host.mark_notifications_seen_batch(NotificationMarkSeenBatchInput { items })
                    .await
                    .map_err(|e| e.to_string())?;
            }
            Ok::<_, String>(())
        },
        |s, result, _tx| match result {
            Ok(()) => s.notification_unseen = 0,
            Err(error) => s.ui.toasts.error(error),
        },
    );
}
