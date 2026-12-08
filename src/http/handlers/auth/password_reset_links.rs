use laravel::auth::{Passwords, ResetPasswordEmail};
use laravel::inertia::{self, Page};
use laravel::mail;
use laravel::prelude::*;

use crate::demo::DemoConfig;
use crate::demo::lab::form_encode;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[validate(required, email)]
    email: String,
}

pub async fn create() -> Page {
    inertia::render("auth/ForgotPassword", ())
}

pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ForgotPassword>) -> laravel::Result<Redirect> {
    // The link is built from this workspace's address: in path mode the reset page's route has
    // `{tenant}` in front of `{token}`, which the framework's own link can't fill.
    let address = laravel_rust_tenancy::tenancy::current_key()
        .map(|key| DemoConfig::current().workspace_url(&key))
        .unwrap_or_default();
    let email = form.email.clone();
    passwords
        .send_reset_link_with(&form.email, move |user, token| async move {
            let url = format!(
                "{address}/reset-password/{}?email={}",
                form_encode(&token),
                form_encode(&email)
            );
            mail::to(&user).queue(ResetPasswordEmail { url, token }).await
        })
        .await?;

    Ok(Redirect::back().with("status", "If that email has an account, we've sent it a reset link."))
}
