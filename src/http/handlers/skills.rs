use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::claude_skills as files;
use crate::config::services::Agents;

pub async fn index(agents: Section<Agents>) -> laravel::Result<Page> {
    let dir = agents.claude_skills();
    let skills = files::list(&dir).map_err(|e| laravel::Error::msg(format!("Cannot read {}: {e}", dir.display())))?;
    let dir = dir.display().to_string();
    Ok(inertia::render("Skills", props! { skills, dir }))
}

#[laravel::input]
#[validate(anyone)]
pub struct NewSkill {
    #[validate(required)]
    name: String,
    #[validate(required)]
    description: String,
}

pub async fn store(agents: Section<Agents>, Valid(form): Valid<NewSkill>) -> laravel::Result<Redirect> {
    let name = form.name.trim().to_lowercase();
    if let Err(message) = files::create(&agents.claude_skills(), &name, &form.description) {
        invalid!(name => message);
    }
    Ok(Redirect::to(format!("/skills/{name}")))
}

pub async fn show(Params(name): Params<String>, agents: Section<Agents>) -> laravel::Result<Page> {
    let dir = agents.claude_skills();
    let skill = files::read(&dir, &name).ok_or_else(|| laravel::abort(404))?;
    let dir = dir.display().to_string();
    Ok(inertia::render("Skills/Edit", props! { skill, dir }))
}

#[laravel::input]
#[validate(anyone)]
pub struct SkillText {
    #[validate(required)]
    content: String,
}

pub async fn update(
    Params(name): Params<String>,
    agents: Section<Agents>,
    Valid(form): Valid<SkillText>,
) -> laravel::Result<Redirect> {
    if let Err(message) = files::write(&agents.claude_skills(), &name, &form.content) {
        invalid!(content => message);
    }
    Ok(Redirect::back())
}

pub async fn destroy(Params(name): Params<String>, agents: Section<Agents>) -> laravel::Result<Redirect> {
    files::remove(&agents.claude_skills(), &name).map_err(|_| laravel::abort(404))?;
    Ok(Redirect::to("/skills"))
}
