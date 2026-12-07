use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{log_errors, mcp, monitor};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.get("/monitor", monitor::show);
    route.get("/log-errors", log_errors::index);

    route.post("/mcp/runs/{token}", mcp::handle);

    route.fallback(async || laravel::abort(404));
}
