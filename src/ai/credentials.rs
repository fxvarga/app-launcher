use keyring::Entry;

const SERVICE_NAME: &str = "com.al.app";
const GITHUB_TOKEN_KEY: &str = "github_token";
const COPILOT_TOKEN_KEY: &str = "copilot_token";
const GITHUB_USER_KEY: &str = "github_user";
const COPILOT_API_URL_KEY: &str = "copilot_api_url";

pub fn store_github_token(token: &str) -> Result<(), String> {
    let entry = Entry::new(SERVICE_NAME, GITHUB_TOKEN_KEY)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

    entry
        .set_password(token)
        .map_err(|e| format!("Failed to store GitHub token: {}", e))?;

    Ok(())
}

pub fn get_github_token() -> Result<Option<String>, String> {
    let entry = Entry::new(SERVICE_NAME, GITHUB_TOKEN_KEY)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

    match entry.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("Failed to retrieve GitHub token: {}", e)),
    }
}

pub fn store_copilot_token(token: &str) -> Result<(), String> {
    let entry = Entry::new(SERVICE_NAME, COPILOT_TOKEN_KEY)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

    entry
        .set_password(token)
        .map_err(|e| format!("Failed to store Copilot token: {}", e))?;

    Ok(())
}

pub fn get_copilot_token() -> Result<Option<String>, String> {
    let entry = Entry::new(SERVICE_NAME, COPILOT_TOKEN_KEY)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

    match entry.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("Failed to retrieve Copilot token: {}", e)),
    }
}

pub fn store_github_user(username: &str) -> Result<(), String> {
    let entry = Entry::new(SERVICE_NAME, GITHUB_USER_KEY)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

    entry
        .set_password(username)
        .map_err(|e| format!("Failed to store GitHub username: {}", e))?;

    Ok(())
}

pub fn get_github_user() -> Result<Option<String>, String> {
    let entry = Entry::new(SERVICE_NAME, GITHUB_USER_KEY)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

    match entry.get_password() {
        Ok(user) => Ok(Some(user)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("Failed to retrieve GitHub username: {}", e)),
    }
}

pub fn store_copilot_api_url(url: &str) -> Result<(), String> {
    let entry = Entry::new(SERVICE_NAME, COPILOT_API_URL_KEY)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

    entry
        .set_password(url)
        .map_err(|e| format!("Failed to store Copilot API URL: {}", e))?;

    Ok(())
}

pub fn get_copilot_api_url() -> Result<Option<String>, String> {
    let entry = Entry::new(SERVICE_NAME, COPILOT_API_URL_KEY)
        .map_err(|e| format!("Failed to create keyring entry: {}", e))?;

    match entry.get_password() {
        Ok(url) => Ok(Some(url)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("Failed to retrieve Copilot API URL: {}", e)),
    }
}

pub fn clear_credentials() -> Result<(), String> {
    if let Ok(entry) = Entry::new(SERVICE_NAME, GITHUB_TOKEN_KEY) {
        let _ = entry.delete_credential();
    }
    if let Ok(entry) = Entry::new(SERVICE_NAME, COPILOT_TOKEN_KEY) {
        let _ = entry.delete_credential();
    }
    if let Ok(entry) = Entry::new(SERVICE_NAME, GITHUB_USER_KEY) {
        let _ = entry.delete_credential();
    }
    if let Ok(entry) = Entry::new(SERVICE_NAME, COPILOT_API_URL_KEY) {
        let _ = entry.delete_credential();
    }

    Ok(())
}

pub fn has_credentials() -> bool {
    get_github_token().ok().flatten().is_some()
}
