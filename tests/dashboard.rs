use laravel::testing::prelude::*;

#[laravel::test]
async fn the_dashboard_renders(app: Application) {
    app.get("/").await.assert_ok();
}
