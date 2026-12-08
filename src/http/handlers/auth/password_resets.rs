use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::workspace;
use crate::models::User;

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required)]
    token: String,
    #[validate(required, email)]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

/// `{token}` by name: in path mode the route has `{tenant}` in front of it.
#[derive(Debug, serde::Deserialize)]
pub struct TokenParams {
    token: String,
}

#[laravel::auth::page(reset_password)]
pub async fn create(
    Params(TokenParams { token }): Params<TokenParams>,
    Query(ResetLink { email }): Query<ResetLink>,
) -> Page {
    inertia::render("auth/ResetPassword", props! { token, email })
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    passwords.reset(&form.email, &form.token, &form.password).await?;

    Ok(Redirect::to(format!("{}/login", workspace::base())).with("status", "Your password has been reset."))
}
