use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use crate::cookies::CookieJar;
use crate::web_client::build_vrcx_user_agent;
use bytes::Bytes;
use reqwest::Client;
use vrcx_0_core::proxy::with_remote_dns;
use vrcx_0_core::vrchat_endpoints::{
    VRCHAT_API_HOST, VRCHAT_ASSETS_HOST, VRCHAT_FILES_HOST, VRCHAT_LEGACY_CLOUDFRONT_HOST,
    VRCHAT_WIKI_FILES_HOST,
};

pub type Result<T> = std::result::Result<T, ImageFetchError>;

#[derive(Debug, thiserror::Error)]
pub enum ImageFetchError {
    #[error("{0}")]
    Custom(String),
}

impl vrcx_0_contracts::ApplicationErrorSource for ImageFetchError {
    fn into_application_error(self) -> vrcx_0_contracts::ApplicationErrorPayload {
        match self {
            Self::Custom(message) => vrcx_0_contracts::ApplicationErrorPayload::Custom(message),
        }
    }
}

const ART_INSTITUTE_HOST: &str = "www.artic.edu";

pub struct ImageFetcher {
    client: Client,
    allowed_hosts: Mutex<HashSet<String>>,
}

impl ImageFetcher {
    pub fn new(
        cookie_jar: Arc<CookieJar>,
        proxy_url: Option<&str>,
        app_version: &str,
    ) -> Result<Self> {
        let mut builder = Client::builder()
            .cookie_provider(cookie_jar)
            .user_agent(build_vrcx_user_agent(app_version))
            .pool_max_idle_per_host(10)
            .tcp_keepalive(std::time::Duration::from_secs(60))
            .connect_timeout(std::time::Duration::from_secs(10))
            .read_timeout(std::time::Duration::from_secs(30));

        if let Some(proxy) = proxy_url {
            builder = builder.proxy(
                reqwest::Proxy::all(with_remote_dns(proxy).as_ref())
                    .map_err(|e| ImageFetchError::Custom(format!("image cache proxy: {e}")))?,
            );
        }

        let client = builder
            .build()
            .map_err(|e| ImageFetchError::Custom(format!("image cache http client: {e}")))?;

        let mut hosts = HashSet::new();
        hosts.insert(VRCHAT_API_HOST.into());
        hosts.insert(VRCHAT_FILES_HOST.into());
        hosts.insert(VRCHAT_LEGACY_CLOUDFRONT_HOST.into());
        hosts.insert(VRCHAT_ASSETS_HOST.into());

        Ok(Self {
            client,
            allowed_hosts: Mutex::new(hosts),
        })
    }

    pub async fn fetch_image(&self, url: &str) -> Result<Bytes> {
        let parsed = validate_image_url(url, &self.allowed_hosts.lock().unwrap())?;

        // The Art Institute of Chicago turns away programs that do not name themselves here.
        let names_itself = parsed.host_str() == Some(ART_INSTITUTE_HOST);
        let mut request = self.client.get(parsed);
        if names_itself {
            request = request.header("AIC-User-Agent", build_vrcx_user_agent(""));
        }
        let response = request
            .send()
            .await
            .map_err(|e| ImageFetchError::Custom(format!("image fetch: {e}")))?;

        if !response.status().is_success() {
            return Err(ImageFetchError::Custom(format!(
                "image fetch status: {}",
                response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|e| ImageFetchError::Custom(format!("image read: {e}")))?;

        Ok(bytes)
    }
}

/// Pictures the app itself points at that are not on VRChat's own servers: the default
/// emoji, the picture of the day behind the window, the community themes and the people
/// who made the app. No cookie goes there.
fn public_picture(url: &reqwest::Url) -> bool {
    if url.scheme() != "https" || url.port().is_some() {
        return false;
    }
    match url.host_str() {
        Some(VRCHAT_WIKI_FILES_HOST | "avatars.githubusercontent.com") => true,
        Some("epic.gsfc.nasa.gov" | "apod.nasa.gov" | "www.nasa.gov") => true,
        Some("images-assets.nasa.gov" | ART_INSTITUTE_HOST) => true,
        Some("raw.githubusercontent.com") => {
            url.path().starts_with("/Map1en/VRCX-0-Community-Themes/")
        }
        _ => false,
    }
}

fn validate_image_url(url: &str, allowed_hosts: &HashSet<String>) -> Result<reqwest::Url> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|e| ImageFetchError::Custom(format!("invalid image url: {e}")))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| ImageFetchError::Custom("image url has no host".into()))?;
    if !allowed_hosts.contains(host) && !public_picture(&parsed) {
        return Err(ImageFetchError::Custom(format!(
            "invalid image host: {host}"
        )));
    }
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn original_vrcx_hosts() -> HashSet<String> {
        [
            VRCHAT_API_HOST,
            VRCHAT_FILES_HOST,
            VRCHAT_LEGACY_CLOUDFRONT_HOST,
            VRCHAT_ASSETS_HOST,
        ]
        .into_iter()
        .map(str::to_string)
        .collect()
    }

    fn local_fetcher(client: Client) -> ImageFetcher {
        ImageFetcher {
            client,
            allowed_hosts: Mutex::new(HashSet::from(["127.0.0.1".into()])),
        }
    }

    async fn serve_once(
        status: &str,
        body: &str,
        delay: Duration,
    ) -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0_u8; 1024];
            let _ = socket.read(&mut request).await;
            tokio::time::sleep(delay).await;
            let _ = socket.write_all(response.as_bytes()).await;
        });
        (format!("http://{address}/image.png"), task)
    }

    #[test]
    fn image_url_policy_accepts_the_original_exact_host_allowlist() {
        let hosts = original_vrcx_hosts();

        for host in &hosts {
            let url = format!("https://{host}/image/file_1/1/256");
            assert_eq!(
                validate_image_url(&url, &hosts).unwrap().host_str(),
                Some(host.as_str())
            );
        }
    }

    #[test]
    fn image_url_policy_rejects_deceptive_or_unknown_hosts() {
        let hosts = original_vrcx_hosts();

        for url in [
            "https://api.vrchat.cloud.evil.example/image.png",
            "https://api.vrchat.cloud@evil.example/image.png",
            "https://vrchat.cloud/image.png",
            "https://127.0.0.1/image.png",
        ] {
            assert!(validate_image_url(url, &hosts).is_err(), "{url}");
        }
    }

    #[test]
    fn image_url_policy_accepts_the_public_pictures_the_app_points_at() {
        let hosts = original_vrcx_hosts();

        for url in [
            "https://wiki-files.vrchat.com/Handwave.webp",
            "https://avatars.githubusercontent.com/u/1?v=4",
            "https://epic.gsfc.nasa.gov/archive/natural/2026/07/02/jpg/epic_new.jpg",
            "https://apod.nasa.gov/high.jpg",
            "https://www.artic.edu/iiif/2/an-id/full/1686,/0/default.jpg",
            "https://raw.githubusercontent.com/Map1en/VRCX-0-Community-Themes/master/themes/a/preview.webp",
        ] {
            assert!(validate_image_url(url, &hosts).is_ok(), "{url}");
        }
        for url in [
            "http://wiki-files.vrchat.com/Handwave.webp",
            "https://wiki-files.vrchat.com:8443/Handwave.webp",
            "https://raw.githubusercontent.com/someone/else/master/a.png",
            "https://raw.githubusercontent.com/Map1en/VRCX-0-Community-Themes/../../someone/a.png",
        ] {
            assert!(validate_image_url(url, &hosts).is_err(), "{url}");
        }
    }

    #[test]
    fn image_url_policy_rejects_invalid_and_hostless_urls() {
        let hosts = original_vrcx_hosts();

        assert!(validate_image_url("not a url", &hosts).is_err());
        assert!(validate_image_url("file:///tmp/image.png", &hosts).is_err());
    }

    #[tokio::test]
    async fn image_fetcher_returns_success_bodies_and_rejects_error_statuses() {
        let fetcher = local_fetcher(Client::new());
        let (ok_url, ok_server) = serve_once("200 OK", "image-bytes", Duration::ZERO).await;
        assert_eq!(
            fetcher.fetch_image(&ok_url).await.unwrap().as_ref(),
            b"image-bytes"
        );
        ok_server.await.unwrap();

        let (error_url, error_server) =
            serve_once("503 Service Unavailable", "unavailable", Duration::ZERO).await;
        let error = fetcher.fetch_image(&error_url).await.unwrap_err();
        assert!(error.to_string().contains("image fetch status: 503"));
        error_server.await.unwrap();
    }

    #[tokio::test]
    async fn image_fetcher_honors_the_configured_read_timeout() {
        let client = Client::builder()
            .read_timeout(Duration::from_millis(20))
            .build()
            .unwrap();
        let fetcher = local_fetcher(client);
        let (url, server) = serve_once("200 OK", "late", Duration::from_millis(200)).await;

        let error = fetcher.fetch_image(&url).await.unwrap_err();

        assert!(error.to_string().contains("image fetch:"));
        server.await.unwrap();
    }
}
