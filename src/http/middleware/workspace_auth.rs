//! Sign-in gates for workspace pages that redirect by path, not by route name.
//!
//! The framework's `Authenticate` and `RedirectIfAuthenticated` send people to the login and
//! home pages by route name. In path mode those routes sit under `/t/{tenant}`, a parameter the
//! name alone can't fill, so these build the URL from the current workspace's base instead. In
//! subdomain mode the base is empty and they behave like the framework's.

use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::http::handlers::workspace::base;

/// Only signed-in users; a guest goes to this workspace's login page.
#[middleware]
pub async fn signed_in(request: Request, next: Next) -> laravel::Result<Response> {
    if request.authenticated().await? {
        return Ok(next.run(request).await);
    }
    if request.expects_json() {
        return Err(laravel::Error::new(401, std::io::Error::other("Unauthenticated.")));
    }
    Ok(Response::new(Redirect::to(format!("{}/login", base()))))
}

/// Only guests; a signed-in user goes to this workspace's dashboard.
#[middleware]
pub async fn guest_only(request: Request, next: Next) -> laravel::Result<Response> {
    if request.authenticated().await? {
        return Ok(Response::new(Redirect::to(format!("{}/dashboard", base()))));
    }
    Ok(next.run(request).await)
}
