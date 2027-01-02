//! What a notification waits a moment for before it is sent: names and pictures.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::oneshot;
use vrcx_0_application_activity::notification::{
    extract_file_version, fallback_file_version, unresolved_group_id, NotificationResolver,
};
use vrcx_0_application_core::{ImageCache, TaskSupervisor};
use vrcx_0_core::files::extract_file_id;
use vrcx_0_core::location::is_meaningful_world_name;

use super::dispatcher::NotificationJob;

const NOTIFICATION_IMAGE_FIRST_SEND_BUDGET: Duration = Duration::from_secs(1);
const NOTIFICATION_LOCATION_NAME_FIRST_SEND_BUDGET: Duration = Duration::from_secs(2);

pub(super) async fn resolve_world_name_with_budget(
    tasks: &TaskSupervisor,
    resolver: Arc<NotificationResolver>,
    job: &NotificationJob,
) -> Option<(String, String)> {
    if is_meaningful_world_name(&job.delivery.entry.content.world_name) {
        return None;
    }
    let endpoint = job.endpoint.clone();
    let delivery = job.delivery.clone();
    spawn_with_budget(
        tasks,
        NOTIFICATION_LOCATION_NAME_FIRST_SEND_BUDGET,
        async move { resolver.world_name(&endpoint, &delivery).await },
    )
    .await
}

pub(super) async fn resolve_group_name_with_budget(
    tasks: &TaskSupervisor,
    resolver: Arc<NotificationResolver>,
    job: &NotificationJob,
) -> Option<String> {
    let group_id = unresolved_group_id(&job.delivery.entry.content)?;
    let endpoint = job.endpoint.clone();
    spawn_with_budget(
        tasks,
        NOTIFICATION_LOCATION_NAME_FIRST_SEND_BUDGET,
        async move { resolver.group_name(&endpoint, &group_id).await },
    )
    .await
}

async fn spawn_with_budget<T: Send + 'static>(
    tasks: &TaskSupervisor,
    budget: Duration,
    task: impl Future<Output = Option<T>> + Send + 'static,
) -> Option<T> {
    let (result_tx, result_rx) = oneshot::channel();
    tasks.spawn(async move {
        let _ = result_tx.send(task.await);
    });
    tokio::time::timeout(budget, result_rx).await.ok()?.ok()?
}

#[derive(Clone)]
pub(crate) struct LocalImageRequest {
    pub(crate) url: String,
    pub(crate) file_id: String,
    pub(crate) version: String,
}

pub(crate) fn local_image_request(image_url: &str) -> Option<LocalImageRequest> {
    let url = image_url.trim();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return None;
    }
    // Badges and other assets are files without an ID. The fetcher asks only VRChat's hosts.
    let file_id = extract_file_id(url)
        .unwrap_or_else(|| url.split(['?', '#']).next().unwrap_or(url).to_string());
    let version = extract_file_version(url, &file_id).unwrap_or_else(|| fallback_file_version(url));
    if version.is_empty() {
        return None;
    }
    Some(LocalImageRequest {
        url: url.to_string(),
        file_id,
        version,
    })
}

pub(super) async fn resolve_local_image_with_budget(
    tasks: &TaskSupervisor,
    image_cache: Arc<ImageCache>,
    image_url: &str,
) -> Option<String> {
    let request = local_image_request(image_url)?;
    spawn_with_budget(
        tasks,
        NOTIFICATION_IMAGE_FIRST_SEND_BUDGET,
        fetch_local_image(image_cache, request),
    )
    .await
}

async fn fetch_local_image(
    image_cache: Arc<ImageCache>,
    request: LocalImageRequest,
) -> Option<String> {
    image_cache
        .get_image(&request.url, &request.file_id, &request.version)
        .await
        .ok()
}

#[cfg(test)]
mod tests {
    use super::local_image_request;

    #[test]
    fn a_picture_without_a_file_id_is_kept_under_its_address() {
        let badge = "https://assets.vrchat.com/badges/fa/bdgai_1.png?v=2";
        let request = local_image_request(badge).expect("a badge is a picture");
        assert_eq!(request.url, badge);
        assert_eq!(
            request.file_id,
            "https://assets.vrchat.com/badges/fa/bdgai_1.png"
        );
        assert_eq!(request.version, "bdgai_1.png");

        let file = "https://api.vrchat.cloud/api/1/image/file_12ab-34/7/256";
        let request = local_image_request(file).expect("a file is a picture");
        assert_eq!(
            (request.file_id.as_str(), request.version.as_str()),
            ("file_12ab-34", "7")
        );

        assert!(local_image_request("not an address").is_none());
        assert!(local_image_request("https://assets.vrchat.com/").is_none());
    }
}
