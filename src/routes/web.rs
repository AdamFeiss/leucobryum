use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{connectors, dashboard, inbox, inbox_selection, logs, runs, settings, skills};

pub fn routes(route: &mut Router) {
    route.get("/", dashboard::show);

    route.get("/inbox", inbox::index);
    route.post("/inbox/sync", inbox::sync);
    route.post("/inbox/dismiss", inbox_selection::dismiss);
    route.post("/inbox/start", inbox_selection::start);
    route.post("/inbox/done", inbox_selection::done);
    route.post("/inbox/wont-do", inbox_selection::wont_do);
    route.post("/inbox/{ticket}/approve", inbox::approve);
    route.post("/inbox/{ticket}/dismiss", inbox::dismiss);
    route.post("/inbox/{ticket}/done", inbox::done);
    route.post("/inbox/{ticket}/wont-do", inbox::wont_do);

    route.get("/skills", skills::index);
    route.post("/skills", skills::store);
    route.get("/skills/{name}", skills::show);
    route.post("/skills/{name}", skills::update);
    route.post("/skills/{name}/delete", skills::destroy);

    route.get("/runs/new", runs::create_form);
    route.post("/runs", runs::store);
    route.get("/runs/{agent_run}", runs::show);
    route.post("/runs/{agent_run}/pause", runs::pause);
    route.post("/runs/{agent_run}/resume", runs::resume);
    route.post("/runs/{agent_run}/cancel", runs::cancel);
    route.post("/runs/{agent_run}/retry", runs::retry);
    route.post("/runs/{agent_run}/update", runs::update);
    route.post("/runs/{agent_run}/delete", runs::destroy);
    route.post("/runs/{agent_run}/message", runs::message);
    route.post("/runs/{agent_run}/push", runs::push);
    route.post("/runs/{agent_run}/editor", runs::open_editor);
    route.post("/runs/{agent_run}/inputs/{input_request}/answer", runs::answer);
    route.post("/runs/{agent_run}/permissions/answer", runs::answer_permissions);

    route.get("/logs", logs::index);

    route.get("/connectors", connectors::index);
    route.post("/connectors/{kind}", connectors::store);
    route.post("/connectors/{kind}/settings", connectors::update_settings);
    route.post("/connectors/{kind}/token", connectors::update_token);
    route.post("/connectors/{kind}/workflow", connectors::update_workflow);
    route.post("/connectors/{kind}/workflow/reset", connectors::reset_workflow);
    route.post("/connectors/{kind}/remove", connectors::destroy);

    route.get("/settings", settings::show);
    route.post("/settings", settings::update);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
