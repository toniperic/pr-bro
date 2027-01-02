//! Classification of GitHub API errors and diagnosis of repository access problems.

use http::{HeaderMap, StatusCode};
use octocrab::Octocrab;

/// What kind of failure a GitHub API error represents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorKind {
    /// Token rejected outright (401).
    Auth,
    /// Primary or secondary rate limit.
    RateLimit,
    /// Token is valid but not authorized for an org's SAML SSO.
    SsoRequired { url: Option<String> },
    /// Token is valid but cannot see a resource (repo/org/user in the query).
    NoAccess,
    /// Anything else (network, 5xx, ...), worth retrying.
    Transient,
}

/// Classify an octocrab error by HTTP status, headers and message.
pub fn classify(err: &octocrab::Error) -> ErrorKind {
    let octocrab::Error::GitHub { source, .. } = err else {
        return ErrorKind::Transient;
    };
    classify_parts(source.status_code, source.headers.as_ref(), &source.message)
}

fn classify_parts(status: StatusCode, headers: Option<&HeaderMap>, message: &str) -> ErrorKind {
    let msg = message.to_lowercase();

    if let Some(sso) = headers.and_then(sso_required_url) {
        return ErrorKind::SsoRequired { url: sso };
    }
    if msg.contains("saml enforcement") || msg.contains("saml sso") {
        return ErrorKind::SsoRequired { url: None };
    }

    match status {
        StatusCode::UNAUTHORIZED => ErrorKind::Auth,
        StatusCode::TOO_MANY_REQUESTS => ErrorKind::RateLimit,
        StatusCode::FORBIDDEN => {
            let exhausted = headers
                .and_then(|h| h.get("x-ratelimit-remaining"))
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v == "0");
            if exhausted || msg.contains("rate limit") {
                ErrorKind::RateLimit
            } else {
                ErrorKind::NoAccess
            }
        }
        StatusCode::NOT_FOUND | StatusCode::UNPROCESSABLE_ENTITY => ErrorKind::NoAccess,
        _ => ErrorKind::Transient,
    }
}

/// Parse `x-github-sso: required; url=https://...`.
/// Returns `Some(url)` when SSO authorization is required (url may be absent).
fn sso_required_url(headers: &HeaderMap) -> Option<Option<String>> {
    let value = headers.get("x-github-sso")?.to_str().ok()?;
    if !value.trim_start().starts_with("required") {
        return None;
    }
    let url = value
        .split(';')
        .map(str::trim)
        .find_map(|part| part.strip_prefix("url="))
        .map(str::to_string);
    Some(url)
}

/// Extract `repo:owner/name` qualifiers from a search query.
pub fn repo_qualifiers(query: &str) -> Vec<String> {
    query
        .split_whitespace()
        .filter_map(|tok| tok.strip_prefix("repo:"))
        .map(|r| r.trim_matches('"').to_string())
        .filter(|r| r.contains('/'))
        .collect()
}

const TOKEN_SETTINGS_URL: &str = "https://github.com/settings/tokens";

/// The token works but can't access something in the query.
///
/// `summary` is short and link-free (suitable for the TUI); `Display` also
/// includes `links`, which are printed to the terminal where they can be clicked.
#[derive(Debug, Clone, PartialEq)]
pub struct AccessError {
    pub summary: String,
    pub links: Vec<String>,
}

impl std::fmt::Display for AccessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.summary)?;
        for link in &self.links {
            write!(f, "\n    {link}")?;
        }
        Ok(())
    }
}

impl std::error::Error for AccessError {}

/// Link line for authorizing a token for an org's SSO.
fn sso_link(url: Option<String>) -> String {
    match url {
        Some(u) => format!("Authorize SSO: {u}"),
        None => format!("Authorize SSO: {TOKEN_SETTINGS_URL} → Configure SSO"),
    }
}

/// Error for a search rejected because the token isn't SSO-authorized.
pub fn sso_error(url: Option<String>) -> AccessError {
    AccessError {
        summary: "Your token is valid but not authorized for an organization's SSO.".to_string(),
        links: vec![sso_link(url)],
    }
}

/// Explain why the token can't access the query's targets.
///
/// Probes each `repo:` qualifier with `GET /repos/{owner}/{repo}` and inspects the
/// response status plus the `x-github-sso` / `x-oauth-scopes` headers.
pub async fn diagnose_access(client: &Octocrab, query: &str, original: &str) -> AccessError {
    let repos = repo_qualifiers(query);
    let mut lines = Vec::new();
    let mut links = Vec::new();

    for repo in &repos {
        let response = match client._get(format!("/repos/{repo}")).await {
            Ok(r) => r,
            Err(_) => continue,
        };
        let status = response.status();
        let headers = response.headers();
        if status.is_success() {
            continue;
        }
        let org = repo.split('/').next().unwrap_or(repo);

        if let Some(url) = sso_required_url(headers) {
            lines.push(format!(
                "{repo}: your token is valid but not authorized for the '{org}' organization's SSO."
            ));
            let link = sso_link(url);
            if !links.contains(&link) {
                links.push(link);
            }
            continue;
        }

        let scopes = headers
            .get("x-oauth-scopes")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let hint = match scopes {
            Some(s) if !s.split(',').any(|x| x.trim() == "repo") => format!(
                "your classic token is missing the 'repo' scope (has: {}). Regenerate it with 'repo' and authorize SSO for '{org}'.",
                if s.trim().is_empty() { "none" } else { s.trim() }
            ),
            Some(_) => format!(
                "the repo doesn't exist, or your account can't see it. Check the name and your membership of '{org}'."
            ),
            None => format!(
                "the repo doesn't exist, or your fine-grained token doesn't include it. Its resource owner must be '{org}' with this repo selected (Pull requests + Contents: read)."
            ),
        };
        lines.push(format!("{repo} ({}): {hint}", status.as_u16()));
    }

    if lines.is_empty() {
        AccessError {
            summary: format!("GitHub refused the search: {original}. Your token works, but may lack access to a repo/org in this query, or may need SSO authorization."),
            links: vec![format!("Token settings: {TOKEN_SETTINGS_URL}")],
        }
    } else {
        AccessError {
            summary: format!(
                "No access to repositories in this query:\n    {}",
                lines.join("\n    ")
            ),
            links,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http::HeaderValue;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(*k, HeaderValue::from_static(v));
        }
        h
    }

    #[test]
    fn unauthorized_is_auth() {
        assert_eq!(
            classify_parts(StatusCode::UNAUTHORIZED, None, "Bad credentials"),
            ErrorKind::Auth
        );
    }

    #[test]
    fn sso_header_wins_over_status() {
        let h = headers(&[(
            "x-github-sso",
            "required; url=https://github.com/orgs/acme/sso?authorization_request=abc",
        )]);
        assert_eq!(
            classify_parts(
                StatusCode::FORBIDDEN,
                Some(&h),
                "Resource protected by organization SAML enforcement"
            ),
            ErrorKind::SsoRequired {
                url: Some("https://github.com/orgs/acme/sso?authorization_request=abc".into())
            }
        );
    }

    #[test]
    fn sso_message_without_header() {
        assert_eq!(
            classify_parts(StatusCode::FORBIDDEN, None, "Resource protected by organization SAML enforcement. You must grant your Personal Access token access to this organization."),
            ErrorKind::SsoRequired { url: None }
        );
    }

    #[test]
    fn sso_partial_results_header_is_not_required() {
        let h = headers(&[("x-github-sso", "partial-results; organizations=123")]);
        assert_eq!(
            classify_parts(
                StatusCode::UNPROCESSABLE_ENTITY,
                Some(&h),
                "Validation Failed"
            ),
            ErrorKind::NoAccess
        );
    }

    #[test]
    fn forbidden_with_exhausted_quota_is_rate_limit() {
        let h = headers(&[("x-ratelimit-remaining", "0")]);
        assert_eq!(
            classify_parts(StatusCode::FORBIDDEN, Some(&h), "Forbidden"),
            ErrorKind::RateLimit
        );
    }

    #[test]
    fn plain_forbidden_is_no_access() {
        assert_eq!(
            classify_parts(StatusCode::FORBIDDEN, None, "Forbidden"),
            ErrorKind::NoAccess
        );
    }

    #[test]
    fn validation_failed_is_no_access() {
        assert_eq!(
            classify_parts(StatusCode::UNPROCESSABLE_ENTITY, None, "Validation Failed"),
            ErrorKind::NoAccess
        );
    }

    #[test]
    fn server_error_is_transient() {
        assert_eq!(
            classify_parts(StatusCode::BAD_GATEWAY, None, "Bad Gateway"),
            ErrorKind::Transient
        );
    }

    #[test]
    fn access_error_summary_has_no_links_but_display_does() {
        let e = sso_error(Some(
            "https://github.com/orgs/acme/sso?authorization_request=abc".into(),
        ));
        assert!(!e.summary.contains("http"));
        assert!(e
            .to_string()
            .contains("Authorize SSO: https://github.com/orgs/acme/sso"));
    }

    #[test]
    fn sso_error_without_url_points_to_token_settings() {
        assert!(sso_error(None)
            .to_string()
            .contains("https://github.com/settings/tokens"));
    }

    #[test]
    fn extracts_repo_qualifiers() {
        assert_eq!(
            repo_qualifiers("is:pr is:open review-requested:@me repo:acme/a -author:@me repo:\"acme/b\" org:acme"),
            vec!["acme/a".to_string(), "acme/b".to_string()]
        );
    }
}
