pub fn validated_url(input: &str) -> Result<url::Url, String> {
    let url = url::Url::parse(input).map_err(|e| format!("Invalid URL: {e}"))?;
    if !["https", "http"].contains(&url.scheme()) || url.host_str().is_none() {
        return Err("Only HTTP and HTTPS links can be opened".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Links containing embedded credentials are not allowed".into());
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_url_rejects_script_and_file_schemes() {
        assert!(validated_url("javascript:alert(1)").is_err());
        assert!(validated_url("file:///C:/secret").is_err());
        assert!(validated_url("https://example.com/a?q=x").is_ok());
    }
}
