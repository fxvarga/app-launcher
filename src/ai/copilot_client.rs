use crate::ai::credentials::{get_copilot_token, store_copilot_token};
use crate::ai::models::{ChatMessage, CopilotChatRequest, CopilotChatResponse, CopilotModel};
use reqwest::Client;
use std::time::Duration;

const DEFAULT_COPILOT_API_URL: &str = "https://api.githubcopilot.com";
const GITHUB_COPILOT_TOKEN_URL: &str = "https://api.github.com/copilot_internal/v2/token";

pub struct CopilotClient {
    client: Client,
    github_token: String,
    copilot_token: Option<String>,
    api_url: String,
}

impl CopilotClient {
    pub fn new(github_token: String) -> Self {
        Self {
            client: Client::builder()
                .user_agent("AppLauncher/1.0")
                .timeout(Duration::from_secs(60))
                .build()
                .expect("Failed to create HTTP client"),
            github_token,
            copilot_token: None,
            api_url: DEFAULT_COPILOT_API_URL.to_string(),
        }
    }

    pub fn with_copilot_token(github_token: String, copilot_token: String) -> Self {
        Self {
            client: Client::builder()
                .user_agent("AppLauncher/1.0")
                .timeout(Duration::from_secs(60))
                .build()
                .expect("Failed to create HTTP client"),
            github_token,
            copilot_token: Some(copilot_token),
            api_url: DEFAULT_COPILOT_API_URL.to_string(),
        }
    }

    pub fn is_authenticated(&self) -> bool {
        self.copilot_token.is_some()
    }

    pub async fn authenticate(&mut self) -> Result<String, String> {
        let response = self
            .client
            .get(GITHUB_COPILOT_TOKEN_URL)
            .header("Authorization", format!("token {}", self.github_token))
            .header("Accept", "application/json")
            .header("Editor-Version", "vscode/1.90.0")
            .header("Editor-Plugin-Version", "copilot/1.0.0")
            .send()
            .await
            .map_err(|e| format!("Failed to get Copilot token: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!(
                "Copilot authentication failed (HTTP {}): {}",
                status, body
            ));
        }

        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| format!("Failed to parse Copilot token response: {}", e))?;

        let token = body["token"]
            .as_str()
            .ok_or("No token in Copilot response")?
            .to_string();

        if let Some(endpoints) = body["endpoints"].as_object() {
            if let Some(api_url) = endpoints.get("api").and_then(|v| v.as_str()) {
                self.api_url = api_url.to_string();
            }
        }

        self.copilot_token = Some(token.clone());
        let _ = store_copilot_token(&token);

        Ok(token)
    }

    pub async fn list_models(&self) -> Result<Vec<CopilotModel>, String> {
        let token = self
            .copilot_token
            .as_ref()
            .ok_or("Not authenticated with Copilot")?;

        let short_timeout_client = Client::builder()
            .user_agent("AppLauncher/1.0")
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

        let response = short_timeout_client
            .get(&format!("{}/models", self.api_url))
            .bearer_auth(token)
            .header("Accept", "application/json")
            .header("Editor-Version", "vscode/1.90.0")
            .header("Editor-Plugin-Version", "copilot/1.0.0")
            .header("Copilot-Integration-Id", "vscode-chat")
            .send()
            .await
            .map_err(|e| format!("Failed to list models: {}", e))?;

        if !response.status().is_success() {
            return Ok(Self::default_models());
        }

        let body: serde_json::Value = response
            .text()
            .await
            .map_err(|e| format!("Failed to read models response: {}", e))?
            .parse()
            .map_err(|e| format!("Failed to parse models JSON: {}", e))?;

        let models_array = body["data"]
            .as_array()
            .or_else(|| body["models"].as_array())
            .or_else(|| body.as_array());

        let models = if let Some(models_array) = models_array {
            let parsed: Vec<CopilotModel> = models_array
                .iter()
                .filter_map(|m| {
                    let id = m["id"]
                        .as_str()
                        .or_else(|| m["name"].as_str())
                        .or_else(|| m["model"].as_str())?;
                    let name = m["name"]
                        .as_str()
                        .or_else(|| m["display_name"].as_str())
                        .or_else(|| m["id"].as_str())
                        .unwrap_or(id);
                    let capabilities = if let Some(caps) = m["capabilities"].as_array() {
                        caps.iter()
                            .filter_map(|c| c.as_str().map(|s| s.to_string()))
                            .collect()
                    } else {
                        vec!["chat".to_string()]
                    };
                    Some(CopilotModel {
                        id: id.to_string(),
                        name: name.to_string(),
                        version: m["version"].as_str().map(|s| s.to_string()),
                        capabilities,
                    })
                })
                .collect();
            if parsed.is_empty() {
                Self::default_models()
            } else {
                parsed
            }
        } else {
            Self::default_models()
        };

        Ok(models)
    }

    fn default_models() -> Vec<CopilotModel> {
        vec![
            CopilotModel {
                id: "gpt-4o".to_string(),
                name: "GPT-4 Optimized".to_string(),
                version: None,
                capabilities: vec!["chat".to_string()],
            },
            CopilotModel {
                id: "gpt-4o-mini".to_string(),
                name: "GPT-4 Mini".to_string(),
                version: None,
                capabilities: vec!["chat".to_string()],
            },
            CopilotModel {
                id: "claude-3.5-sonnet".to_string(),
                name: "Claude 3.5 Sonnet".to_string(),
                version: None,
                capabilities: vec!["chat".to_string()],
            },
        ]
    }

    pub async fn chat_completion(
        &self,
        request: CopilotChatRequest,
    ) -> Result<CopilotChatResponse, String> {
        let token = self
            .copilot_token
            .as_ref()
            .ok_or("Not authenticated with Copilot")?;

        let response = self
            .client
            .post(format!("{}/chat/completions", self.api_url))
            .bearer_auth(token)
            .header("Editor-Version", "vscode/1.90.0")
            .header("Editor-Plugin-Version", "copilot/1.0.0")
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("Chat request failed: {}", e))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Chat API error (HTTP {}): {}", status, body));
        }

        let body_text = response
            .text()
            .await
            .map_err(|e| format!("Failed to read chat response: {}", e))?;
        let chat_response: CopilotChatResponse = serde_json::from_str(&body_text)
            .map_err(|e| format!("Failed to parse chat response: {}", e))?;

        Ok(chat_response)
    }

    pub async fn ask(&self, prompt: &str, model: &str) -> Result<String, String> {
        let request = CopilotChatRequest {
            model: model.to_string(),
            messages: vec![ChatMessage {
                role: "user".to_string(),
                content: prompt.to_string(),
            }],
            max_tokens: Some(2000),
            temperature: Some(0.7),
            stream: false,
        };

        let response = self.chat_completion(request).await?;
        response
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .ok_or_else(|| "No response from AI".to_string())
    }
}
