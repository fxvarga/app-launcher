pub mod copilot_client;
pub mod credentials;
pub mod device_flow;
pub mod models;

pub use copilot_client::CopilotClient;
pub use credentials::{
    clear_credentials, get_copilot_api_url, get_copilot_token, get_github_token, get_github_user,
    has_credentials, store_copilot_api_url, store_copilot_token, store_github_token,
    store_github_user,
};
pub use device_flow::DeviceFlowAuth;
pub use models::{
    ChatHistory, ChatMessage, CopilotChatRequest, CopilotChatResponse, CopilotChoice, CopilotModel,
    CopilotSettings, CopilotUsage, DeviceFlowResponse, GitHubTokenResponse, DEFAULT_MODELS,
};
