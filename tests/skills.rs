use laravel::testing::prelude::*;

fn dir() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("jar-skills-http-{}", std::process::id()))
}

fn skills_app() -> Application {
    let _ = std::fs::remove_dir_all(dir());
    app::testing::configure()
        .with_env("JAR_CLAUDE_SKILLS_DIR", dir().display().to_string())
        .create()
}

#[laravel::test(app = skills_app)]
async fn skills_are_created_edited_and_deleted_from_the_page(app: Application) -> laravel::Result<()> {
    app.get("/skills")
        .await
        .assert_inertia()
        .component("Skills")
        .has_count("skills", 0);

    app.post("/skills")
        .form([("name", "Demo"), ("description", "Does a demo.")])
        .await
        .assert_redirect();
    app.get("/skills")
        .await
        .assert_inertia()
        .has_count("skills", 1)
        .equals("skills.0.name", "demo")
        .equals("skills.0.description", "Does a demo.");

    let text = "---\nname: demo\ndescription: Changed.\n---\nBody\n";
    app.post("/skills/demo").form([("content", text)]).await;
    app.get("/skills/demo")
        .await
        .assert_inertia()
        .component("Skills/Edit")
        .equals("skill.content", text);

    // Text that is not a skill is refused, and the file keeps its content.
    app.post("/skills/demo").form([("content", "just text")]).await;
    assert_eq!(std::fs::read_to_string(dir().join("demo/SKILL.md")).unwrap(), text);

    // A name cannot reach outside the skills directory.
    app.post("/skills")
        .form([("name", "../escape"), ("description", "x")])
        .await;
    assert!(!dir().parent().unwrap().join("escape").exists());
    app.get("/skills/..%2Fetc").await.assert_status(404);

    app.post("/skills/demo/delete").await.assert_redirect();
    app.get("/skills/demo").await.assert_status(404);
    Ok(())
}
