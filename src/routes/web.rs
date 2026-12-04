use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{dashboard, inbox, inbox_selection, logs, runs, settings};

pub fn routes(route: &mut Router) {
    route.get("/", dashboard::show);

    route.get("/inbox", inbox::index);
    route.post("/inbox/sync", inbox::sync);
    route.post("/inbox/dismiss", inbox_selection::dismiss);
    route.post("/inbox/start", inbox_selection::start);
    route.post("/inbox/{ticket}/approve", inbox::approve);
    route.post("/inbox/{ticket}/dismiss", inbox::dismiss);

    route.get("/runs/new", runs::create_form);
    route.post("/runs", runs::store);
    route.get("/runs/{agent_run}", runs::show);
    route.post("/runs/{agent_run}/pause", runs::pause);
    route.post("/runs/{agent_run}/resume", runs::resume);
    route.post("/runs/{agent_run}/cancel", runs::cancel);
    route.post("/runs/{agent_run}/retry", runs::retry);
    route.post("/runs/{agent_run}/push", runs::push);
    route.post("/runs/{agent_run}/editor", runs::open_editor);
    route.post("/runs/{agent_run}/inputs/{input_request}/answer", runs::answer);
    route.post("/runs/{agent_run}/permissions/answer", runs::answer_permissions);

    route.get("/logs", logs::index);

    route.get("/settings", settings::show);
    route.post("/settings", settings::update);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
