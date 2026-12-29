// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Lend8:Mortgages
// SPDX-License-Identifier: Apache-2.0

//! Axum server setup for Lend8:Mortgages - state binding and routes
//! (`DESIGN.md` §4).

use crate::handlers::{self, AppState};
use axum::routing::{get, post};

/// Build the mortgages service state from the shell core.
pub async fn build_state(core: sentin8::shell::ServiceCore) -> anyhow::Result<AppState> {
    let config = crate::config::MortgagesConfig::from_env();
    let workload_registry = match sentin8::auth::workload_registry::WorkloadMap::boot_load(
        "lend8:mortgages",
    )
    .await
    {
        Ok(map) => map,
        Err(error) => {
            tracing::warn!(%error, "mortgages: workload registry map unavailable at boot - certificate fallback fails closed");
            sentin8::auth::workload_registry::WorkloadMap::boot_load_empty("lend8:mortgages")
        }
    };
    Ok(AppState {
        config: std::sync::Arc::new(config),
        pool: core.pool.clone(),
        policy: core.admin.policy.clone(),
        workload_registry,
    })
}

/// Add mortgages routes onto the shell router.
pub fn routes(router: axum::Router<AppState>) -> axum::Router<AppState> {
    router
        .route("/v1/health", get(handlers::health))
        .route(
            "/v1/mortgages",
            get(handlers::list_mortgages).post(handlers::create_mortgage),
        )
        .route("/v1/mortgages/{id}", get(handlers::get_mortgage))
        .route("/v1/mortgages/{id}/post", post(handlers::post_mortgage))
        .route("/v1/mortgages/{id}/status", post(handlers::transition_status))
        .route("/v1/internal/schedules/run", post(handlers::run_schedule))
        // Operator surface (SDUI, DESIGN.md §4)
        .route("/v1/admin/ui/{page}", get(crate::admin_ui::get_admin_ui))
        .route("/v1/admin/overview", get(crate::admin_ui::admin_overview))
        .route(
            "/v1/admin/mortgages",
            get(crate::admin_ui::admin_mortgages).post(crate::admin_ui::admin_create_mortgage),
        )
        .route("/v1/admin/settings", get(crate::admin_ui::admin_settings))
}
