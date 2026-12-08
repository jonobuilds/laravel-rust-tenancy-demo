use laravel::inertia::Page;

/// The signed-in user's home in a workspace: its overview.
#[laravel::auth::page(home)]
pub async fn show() -> laravel::Result<Page> {
    super::workspace::dashboard().await
}
