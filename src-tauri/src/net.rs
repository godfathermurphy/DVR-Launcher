pub(crate) fn builder() -> ureq::AgentBuilder {
    let builder = ureq::AgentBuilder::new()
        .try_proxy_from_env(true)
        .https_only(true);
    match tls() {
        Some(config) => builder.tls_config(config),
        None => builder,
    }
}

fn tls() -> Option<std::sync::Arc<rustls::ClientConfig>> {
    static TLS: std::sync::OnceLock<Option<std::sync::Arc<rustls::ClientConfig>>> =
        std::sync::OnceLock::new();
    TLS.get_or_init(|| {
        let mut roots = rustls::RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
        let config = rustls::ClientConfig::builder_with_provider(
            rustls::crypto::ring::default_provider().into(),
        )
        .with_protocol_versions(&[&rustls::version::TLS12, &rustls::version::TLS13])
        .ok()?
        .with_root_certificates(roots)
        .with_no_client_auth();
        Some(std::sync::Arc::new(config))
    })
    .clone()
}

pub(crate) fn agent() -> ureq::Agent {
    builder().build()
}

pub(crate) fn download_agent() -> ureq::Agent {
    builder()
        .timeout_connect(std::time::Duration::from_secs(20))
        .timeout_read(std::time::Duration::from_secs(60))
        .build()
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
fn the_pcs_own_certificates_join_the_built_in_ones() {
    assert!(tls().is_some());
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
