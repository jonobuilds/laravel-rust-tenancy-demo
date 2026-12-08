//! The path fallback's resolver: `/t/{key}/…` on the base domain is workspace `{key}`.

use laravel::prelude::*;
use laravel_rust_tenancy::resolvers::TenantResolver;

/// Reads the workspace from `/t/{key}`. The package's `PathResolver` takes the first segment,
/// which here is always `t`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PathTenantResolver;

impl PathTenantResolver {
    /// The key in `/t/{key}/…`, if the path has one.
    #[must_use]
    pub fn key_for_path(path: &str) -> Option<String> {
        let mut segments = path.trim_start_matches('/').split('/');
        match (segments.next(), segments.next()) {
            (Some("t"), Some(key)) if !key.is_empty() => Some(key.to_owned()),
            _ => None,
        }
    }
}

impl TenantResolver for PathTenantResolver {
    fn resolve(&self, request: &Request) -> impl Future<Output = laravel::Result<Option<String>>> + Send {
        std::future::ready(Ok(Self::key_for_path(request.path())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_second_segment() {
        assert_eq!(
            PathTenantResolver::key_for_path("/t/acme/dashboard").as_deref(),
            Some("acme")
        );
        assert_eq!(PathTenantResolver::key_for_path("/t/acme").as_deref(), Some("acme"));
        assert_eq!(PathTenantResolver::key_for_path("/dashboard"), None);
        assert_eq!(PathTenantResolver::key_for_path("/t/"), None);
    }
}
