use crate::ai::models::{DeviceFlowResponse, GitHubTokenResponse};
use reqwest::Client;
use serde_json::json;
use std::time::Duration;

const GITHUB_DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const GITHUB_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const GITHUB_CLIENT_ID: &str = "Iv1.b507a08c87ecfe98";

pub struct DeviceFlowAuth {
    client: Client,
}

impl DeviceFlowAuth {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .user_agent("AppLauncher/1.0")
                .timeout(Duration::from_secs(30))
                .build()
                .expect("Failed to create HTTP client"),
        }
    }

    pub async fn start_device_flow(&self) -> Result<DeviceFlowResponse, String> {
        let response = self
            .client
            .post(GITHUB_DEVICE_CODE_URL)
            .header("Accept", "application/json")
            .json(&json!({
                "client_id": GITHUB_CLIENT_ID,
                "scope": "read:user"
            }))
            .send()
            .await
            .map_err(|e| format!("Failed to start device flow: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("GitHub API error {}: {}", status, body));
        }

        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse response: {}", e))?;

        let device_flow = DeviceFlowResponse {
            device_code: body["device_code"]
                .as_str()
                .ok_or("Missing device_code")?
                .to_string(),
            user_code: body["user_code"]
                .as_str()
                .ok_or("Missing user_code")?
                .to_string(),
            verification_uri: body["verification_uri"]
                .as_str()
                .ok_or("Missing verification_uri")?
                .to_string(),
            expires_in: body["expires_in"].as_u64().ok_or("Missing expires_in")?,
            interval: body["interval"].as_u64().unwrap_or(5),
        };

        Ok(device_flow)
    }

    pub async fn poll_for_token(
        &self,
        device_code: &str,
        interval: u64,
    ) -> Result<GitHubTokenResponse, String> {
        let poll_interval = Duration::from_secs(interval);

        loop {
            tokio::time::sleep(poll_interval).await;

            let response = self
                .client
                .post(GITHUB_TOKEN_URL)
                .header("Accept", "application/json")
                .json(&json!({
                    "client_id": GITHUB_CLIENT_ID,
                    "device_code": device_code,
                    "grant_type": "urn:ietf:params:oauth:grant-type:device_code"
                }))
                .send()
                .await
                .map_err(|e| format!("Poll request failed: {}", e))?;

            let body: serde_json::Value = response
                .json()
                .await
                .map_err(|e| format!("Failed to parse response: {}", e))?;

            if let Some(error) = body.get("error").and_then(|e| e.as_str()) {
                match error {
                    "authorization_pending" => continue,
                    "slow_down" => {
                        tokio::time::sleep(Duration::from_secs(5)).await;
                        continue;
                    }
                    "expired_token" => {
                        return Err("Device code expired. Please try again.".to_string())
                    }
                    "access_denied" => return Err("Access denied by user.".to_string()),
                    _ => {
                        let description = body
                            .get("error_description")
                            .and_then(|d| d.as_str())
                            .unwrap_or("Unknown error");
                        return Err(format!("GitHub error: {} - {}", error, description));
                    }
                }
            }

            let token = GitHubTokenResponse {
                access_token: body["access_token"]
                    .as_str()
                    .ok_or("Missing access_token")?
                    .to_string(),
                token_type: body["token_type"].as_str().unwrap_or("bearer").to_string(),
                scope: body["scope"].as_str().unwrap_or("").to_string(),
            };

            return Ok(token);
        }
    }

    pub async fn get_user_info(&self, token: &str) -> Result<String, String> {
        let response = self
            .client
            .get("https://api.github.com/user")
            .header("Authorization", format!("token {}", token))
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("Failed to get user info: {}", e))?;

        if !response.status().is_success() {
            return Err(format!(
                "Failed to get user info: HTTP {}",
                response.status()
            ));
        }

        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse user info: {}", e))?;
        let username = body["login"]
            .as_str()
            .ok_or("No login in response")?
            .to_string();
        let email = body
            .get("email")
            .and_then(|e| e.as_str())
            .map(|s| s.to_string());

        Ok(username)
    }
}
