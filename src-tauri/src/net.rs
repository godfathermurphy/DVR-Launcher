pub(crate) fn builder() -> ureq::AgentBuilder {
    ureq::AgentBuilder::new()
        .try_proxy_from_env(true)
        .https_only(true)
}

pub(crate) fn agent() -> ureq::Agent {
    builder().build()
}

pub(crate) const JSON_LIMIT: u64 = 16 << 20;

pub(crate) fn capped(response: ureq::Response, limit: u64) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(std::io::Error::other("the answer is larger than expected"));
    }
    Ok(bytes)
}

pub(crate) fn json(response: ureq::Response) -> std::io::Result<serde_json::Value> {
    serde_json::from_slice(&capped(response, JSON_LIMIT)?).map_err(std::io::Error::other)
}

#[cfg(test)]
#[test]
fn plain_http_is_refused_before_anything_is_sent() {
    let error = agent()
        .get("http://example.invalid/file.zip")
        .call()
        .unwrap_err();
    assert!(
        error.to_string().to_lowercase().contains("https"),
        "{error}"
    );
}
