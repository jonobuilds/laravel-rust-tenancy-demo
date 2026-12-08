//! The central site, which needs no workspace: the landing page, the live count, "under the
//! hood", the health check, and a host that belongs to no workspace.

use laravel::testing::prelude::*;

#[laravel::test]
async fn the_landing_page_renders(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Landing")
        .equals("limit", 50);
}

#[laravel::test]
async fn the_count_is_public(app: Application) {
    app.get("/workspaces/count")
        .await
        .assert_ok()
        .assert_json(json!({ "in_use": 0 }));
}

#[laravel::test]
async fn under_the_hood_renders(app: Application) {
    app.get("/under-the-hood")
        .await
        .assert_ok()
        .assert_inertia()
        .component("UnderTheHood");
}

#[laravel::test]
async fn the_health_check_answers_on_any_host(app: Application) {
    app.get("http://nobody.localhost/up").await.assert_ok();
}

#[laravel::test]
async fn a_host_with_no_workspace_is_not_found(app: Application) {
    app.get("http://nobody.localhost/login").await.assert_not_found();
}
