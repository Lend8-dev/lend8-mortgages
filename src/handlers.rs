// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Lend8:Mortgages
// SPDX-License-Identifier: Apache-2.0

//! Lend8:Mortgages HTTP handlers - mortgage deals and the deal lifecycle
//! (`DESIGN.md` §4).

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::config::MortgagesConfig;
use crate::policy::Engine;

/// Shared application state bound into the shell.
#[derive(Clone)]
pub struct AppState {
    /// Mortgages configuration.
    pub config: Arc<MortgagesConfig>,
    /// Capped PostgreSQL pool.
    pub pool: sqlx::PgPool,
    /// Shield policy engine - step 5 is the only gate.
    pub policy: Arc<Engine>,
    /// Certificate workload map for bearer-first fallback authentication.
    pub workload_registry: sentin8::auth::workload_registry::WorkloadMap,
}

/// Liveness payload returned by `GET /v1/health`.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct HealthBuild {
    /// `ok` while the process is live.
    pub status: String,
    /// Service short name.
    pub service: String,
    /// Build identity.
    pub version: String,
    /// Build hash.
    pub build: String,
}

/// A mortgage deal as returned by the reads.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct MortgageView {
    /// Deal identifier.
    pub id: Uuid,
    /// The broker who owns the deal.
    pub broker_id: Uuid,
    /// Lifecycle status.
    pub status: String,
    /// Closing date.
    pub closing_date: chrono::DateTime<chrono::Utc>,
    /// Requested mortgage amount.
    pub amount: f64,
    /// Requested loan-to-value ratio.
    pub ltv: f64,
    /// Property province code.
    pub province: String,
    /// Property municipality.
    pub municipality: String,
    /// Applicant credit score summary.
    pub credit_score: Option<f64>,
    /// Applicant yearly income summary.
    pub income_yearly: Option<f64>,
    /// Applicant GDS ratio summary.
    pub gds: Option<f64>,
    /// Applicant TDS ratio summary.
    pub tds: Option<f64>,
}

/// A deal create body.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct MortgageBody {
    /// The broker who owns the deal.
    pub broker_id: Uuid,
    /// Closing date.
    pub closing_date: chrono::DateTime<chrono::Utc>,
    /// Requested mortgage amount.
    pub amount: f64,
    /// Requested loan-to-value ratio.
    pub ltv: f64,
    /// Property province code.
    pub province: String,
    /// Property municipality.
    pub municipality: String,
    /// Applicant credit score summary.
    pub credit_score: Option<f64>,
    /// Applicant yearly income summary.
    pub income_yearly: Option<f64>,
    /// Applicant GDS ratio summary.
    pub gds: Option<f64>,
    /// Applicant TDS ratio summary.
    pub tds: Option<f64>,
}

/// A status change body.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct StatusBody {
    /// The next lifecycle status.
    pub status: String,
}

/// Deal query filters.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct MortgageQuery {
    /// Filter by status.
    pub status: Option<String>,
    /// Maximum rows returned (default 50).
    pub limit: Option<i64>,
}

/// The lifecycle status vocabulary.
pub const STATUSES: &[&str] = &[
    "draft",
    "posted",
    "active",
    "completed",
    "declined",
    "expired",
    "cancelled",
];

/// Terminal lifecycle statuses.
pub const TERMINAL_STATUSES: &[&str] = &["completed", "declined", "expired", "cancelled"];

/// Whether a transition from `from` to `to` is allowed.
///
/// The matrix is: `draft` -> `posted`; `posted` -> `active`, `expired`,
/// `declined` or `cancelled`; `active` -> `completed`, `declined` or
/// `cancelled`. A terminal status allows no transition.
pub fn can_transition(from: &str, to: &str) -> bool {
    if TERMINAL_STATUSES.contains(&from) {
        return false;
    }
    match from {
        "draft" => to == "posted",
        "posted" => matches!(to, "active" | "expired" | "declined" | "cancelled"),
        "active" => matches!(to, "completed" | "declined" | "cancelled"),
        _ => false,
    }
}

/// Validate a deal create body.
pub fn validate_mortgage(body: &MortgageBody) -> Result<(), String> {
    if body.amount <= 0.0 {
        return Err("amount must be positive".into());
    }
    if !(0.0..=100.0).contains(&body.ltv) {
        return Err("ltv must be between 0 and 100".into());
    }
    if body.province.trim().is_empty() {
        return Err("province is required".into());
    }
    if body.municipality.trim().is_empty() {
        return Err("municipality is required".into());
    }
    Ok(())
}

/// Create a draft deal.
///
/// A new deal starts `draft`; it is not matched against criteria until it is
/// posted.
///
/// # Errors
/// Returns `400` for an invalid body, `403` when the caller lacks the write
/// scope.
#[utoipa::path(
    post,
    path = "/v1/mortgages",
    request_body = MortgageBody,
    responses(
        (status = 200, description = "Created deal", body = MortgageView),
        (status = 400, description = "Invalid deal"),
        (status = 403, description = "Missing lend8:mortgages:mortgages:write")
    ),
    security(("lend8:mortgages:mortgages:write" = [])),
    tag = "mortgages"
)]
pub async fn create_mortgage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<MortgageBody>,
) -> Result<Json<MortgageView>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "lend8:mortgages:mortgages:write").await?;
    validate_mortgage(&body).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let id = Uuid::new_v4();
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let row = sqlx::query(
        "INSERT INTO mortgages.mortgages \
         (id, env_id, broker_id, status, closing_date, amount, ltv, province, municipality, \
          credit_score, income_yearly, gds, tds) \
         VALUES ($1, $2, $3, 'draft', $4, $5, $6, $7, $8, $9, $10, $11, $12) \
         RETURNING id, broker_id, status, closing_date, amount, ltv, province, municipality, \
                   credit_score, income_yearly, gds, tds",
    )
    .bind(id)
    .bind(a.env_id())
    .bind(body.broker_id)
    .bind(body.closing_date)
    .bind(body.amount)
    .bind(body.ltv)
    .bind(body.province.trim())
    .bind(body.municipality.trim())
    .bind(body.credit_score)
    .bind(body.income_yearly)
    .bind(body.gds)
    .bind(body.tds)
    .fetch_one(&mut *conn)
    .await
    .map_err(err_db)?;

    let payload = serde_json::json!({
        "mortgage_id": id,
        "broker_id": body.broker_id,
        "status": "draft",
    });
    let audit = sentin8::audit::AuditEvent::builder()
        .service("lend8:mortgages")
        .action(sentin8::audit::AuditAction::Create)
        .resource("mortgage", id.to_string())
        .actor(a.subject(), "user")
        .tenant(sentin8::config::SYSTEM_ORG_ID, a.env_id())
        .correlation_id(String::new())
        .message("draft deal created")
        .details(payload)
        .build();
    sentin8::audit::journal_insert(&mut *conn, &audit)
        .await
        .map_err(err_db)?;

    conn.commit().await.map_err(err_db)?;

    Ok(Json(row_to_mortgage(row)))
}

/// List deals, newest first, optionally filtered by status.
///
/// # Errors
/// Returns `403` when the caller lacks the read scope.
#[utoipa::path(
    get,
    path = "/v1/mortgages",
    params(MortgageQuery),
    responses(
        (status = 200, description = "Deals", body = Vec<MortgageView>),
        (status = 403, description = "Missing lend8:mortgages:mortgages:read")
    ),
    security(("lend8:mortgages:mortgages:read" = [])),
    tag = "mortgages"
)]
pub async fn list_mortgages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<MortgageQuery>,
) -> Result<Json<Vec<MortgageView>>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "lend8:mortgages:mortgages:read").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let rows = sqlx::query(
        "SELECT id, broker_id, status, closing_date, amount, ltv, province, municipality, \
                credit_score, income_yearly, gds, tds \
         FROM mortgages.mortgages WHERE env_id = $1 \
           AND ($2::TEXT IS NULL OR status = $2) \
         ORDER BY updated_at DESC LIMIT $3",
    )
    .bind(a.env_id())
    .bind(query.status.as_deref())
    .bind(limit)
    .fetch_all(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    let out = rows.into_iter().map(row_to_mortgage).collect();
    Ok(Json(out))
}

/// Read one deal by identifier.
///
/// # Errors
/// Returns `404` when the deal does not exist, `403` when the caller lacks the
/// read scope.
#[utoipa::path(
    get,
    path = "/v1/mortgages/{id}",
    params(("id" = Uuid, Path, description = "Deal identifier")),
    responses(
        (status = 200, description = "Deal", body = MortgageView),
        (status = 404, description = "Deal not found"),
        (status = 403, description = "Missing lend8:mortgages:mortgages:read")
    ),
    security(("lend8:mortgages:mortgages:read" = [])),
    tag = "mortgages"
)]
pub async fn get_mortgage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<MortgageView>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "lend8:mortgages:mortgages:read").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let row = sqlx::query(
        "SELECT id, broker_id, status, closing_date, amount, ltv, province, municipality, \
                credit_score, income_yearly, gds, tds \
         FROM mortgages.mortgages WHERE env_id = $1 AND id = $2",
    )
    .bind(a.env_id())
    .bind(id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    let Some(row) = row else {
        return Err((StatusCode::NOT_FOUND, "mortgage not found".into()));
    };
    Ok(Json(row_to_mortgage(row)))
}

/// Post a draft deal to the marketplace.
///
/// Moves `draft` -> `posted` and writes the posted event to the outbox in the
/// same transaction. A deal in any other status is refused with `409`.
///
/// # Errors
/// Returns `404` when the deal does not exist, `409` for an invalid
/// transition, `403` when the caller lacks the write scope.
#[utoipa::path(
    post,
    path = "/v1/mortgages/{id}/post",
    params(("id" = Uuid, Path, description = "Deal identifier")),
    responses(
        (status = 200, description = "Posted deal", body = MortgageView),
        (status = 404, description = "Deal not found"),
        (status = 409, description = "Deal is not a draft"),
        (status = 403, description = "Missing lend8:mortgages:mortgages:write")
    ),
    security(("lend8:mortgages:mortgages:write" = [])),
    tag = "mortgages"
)]
pub async fn post_mortgage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<MortgageView>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "lend8:mortgages:mortgages:write").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let row = sqlx::query(
        "SELECT id, broker_id, status, closing_date, amount, ltv, province, municipality, \
                credit_score, income_yearly, gds, tds \
         FROM mortgages.mortgages WHERE env_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(a.env_id())
    .bind(id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(err_db)?;
    let Some(row) = row else {
        return Err((StatusCode::NOT_FOUND, "mortgage not found".into()));
    };
    let current: String = row.get("status");
    if !can_transition(&current, "posted") {
        return Err((
            StatusCode::CONFLICT,
            format!("cannot post a deal in status {current}"),
        ));
    }
    let updated = sqlx::query(
        "UPDATE mortgages.mortgages SET status = 'posted', updated_at = now() \
         WHERE env_id = $1 AND id = $2 \
         RETURNING id, broker_id, status, closing_date, amount, ltv, province, municipality, \
                   credit_score, income_yearly, gds, tds",
    )
    .bind(a.env_id())
    .bind(id)
    .fetch_one(&mut *conn)
    .await
    .map_err(err_db)?;

    let payload = serde_json::json!({
        "mortgage_id": id,
        "broker_id": updated.get::<Uuid, _>("broker_id"),
        "closing_date": updated.get::<chrono::DateTime<chrono::Utc>, _>("closing_date"),
        "amount": updated.get::<f64, _>("amount"),
        "ltv": updated.get::<f64, _>("ltv"),
    });
    sentin8::bus::outbox::insert_outbox_row(
        &mut *conn,
        a.env_id(),
        "mortgages",
        "lend8:mortgages:mortgage:posted",
        &payload,
    )
    .await
    .map_err(|_| err_db(()))?;

    let audit = sentin8::audit::AuditEvent::builder()
        .service("lend8:mortgages")
        .action(sentin8::audit::AuditAction::Update)
        .resource("mortgage", id.to_string())
        .actor(a.subject(), "user")
        .tenant(sentin8::config::SYSTEM_ORG_ID, a.env_id())
        .correlation_id(String::new())
        .message("deal posted")
        .details(payload)
        .build();
    sentin8::audit::journal_insert(&mut *conn, &audit)
        .await
        .map_err(err_db)?;

    conn.commit().await.map_err(err_db)?;
    Ok(Json(row_to_mortgage(updated)))
}

/// Move a deal to a new lifecycle status.
///
/// The transition is checked against the lifecycle matrix. When the target is
/// terminal, every active offer on the deal settles via
/// `lend8:mortgages:mortgage:status` in the outbox.
///
/// # Errors
/// Returns `404` when the deal does not exist, `409` for an invalid
/// transition, `400` for an unknown status, `403` without the write scope.
#[utoipa::path(
    post,
    path = "/v1/mortgages/{id}/status",
    params(("id" = Uuid, Path, description = "Deal identifier")),
    request_body = StatusBody,
    responses(
        (status = 200, description = "Updated deal", body = MortgageView),
        (status = 400, description = "Unknown status"),
        (status = 404, description = "Deal not found"),
        (status = 409, description = "Invalid transition"),
        (status = 403, description = "Missing lend8:mortgages:mortgages:write")
    ),
    security(("lend8:mortgages:mortgages:write" = [])),
    tag = "mortgages"
)]
pub async fn transition_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<StatusBody>,
) -> Result<Json<MortgageView>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "lend8:mortgages:mortgages:write").await?;
    let next = body.status.trim();
    if !STATUSES.contains(&next) {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("unknown status: {next}"),
        ));
    }
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let row = sqlx::query(
        "SELECT status FROM mortgages.mortgages WHERE env_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(a.env_id())
    .bind(id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(err_db)?;
    let Some(row) = row else {
        return Err((StatusCode::NOT_FOUND, "mortgage not found".into()));
    };
    let current: String = row.get("status");
    if !can_transition(&current, next) {
        return Err((
            StatusCode::CONFLICT,
            format!("cannot move a deal from {current} to {next}"),
        ));
    }
    let updated = sqlx::query(
        "UPDATE mortgages.mortgages SET status = $3, updated_at = now() \
         WHERE env_id = $1 AND id = $2 \
         RETURNING id, broker_id, status, closing_date, amount, ltv, province, municipality, \
                   credit_score, income_yearly, gds, tds",
    )
    .bind(a.env_id())
    .bind(id)
    .bind(next)
    .fetch_one(&mut *conn)
    .await
    .map_err(err_db)?;

    let terminal = TERMINAL_STATUSES.contains(&next);
    let payload = serde_json::json!({
        "mortgage_id": id,
        "from": current,
        "to": next,
        "terminal": terminal,
    });
    sentin8::bus::outbox::insert_outbox_row(
        &mut *conn,
        a.env_id(),
        "mortgages",
        "lend8:mortgages:mortgage:status",
        &payload,
    )
    .await
    .map_err(|_| err_db(()))?;

    let audit = sentin8::audit::AuditEvent::builder()
        .service("lend8:mortgages")
        .action(sentin8::audit::AuditAction::Update)
        .resource("mortgage", id.to_string())
        .actor(a.subject(), "user")
        .tenant(sentin8::config::SYSTEM_ORG_ID, a.env_id())
        .correlation_id(String::new())
        .message("deal status changed")
        .details(payload)
        .build();
    sentin8::audit::journal_insert(&mut *conn, &audit)
        .await
        .map_err(err_db)?;

    conn.commit().await.map_err(err_db)?;
    Ok(Json(row_to_mortgage(updated)))
}

/// Internal schedule entry point - the closing-date expiry sweep.
///
/// Every posted deal whose closing date has passed moves to `expired` and
/// writes `lend8:mortgages:mortgage:expired` to the outbox.
///
/// # Errors
/// Returns `403` when the caller lacks the write scope.
#[utoipa::path(
    post,
    path = "/v1/internal/schedules/run",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Schedule acknowledged"),
        (status = 403, description = "Missing lend8:mortgages:mortgages:write")
    ),
    security(("lend8:mortgages:mortgages:write" = [])),
    tag = "mortgages"
)]
pub async fn run_schedule(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "lend8:mortgages:mortgages:write").await?;
    let schedule_type = body["schedule_type"]
        .as_str()
        .unwrap_or("mortgage-expiry")
        .to_string();
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let expired = sqlx::query(
        "UPDATE mortgages.mortgages SET status = 'expired', updated_at = now() \
         WHERE env_id = $1 AND status = 'posted' AND closing_date < now() \
         RETURNING id",
    )
    .bind(a.env_id())
    .fetch_all(&mut *conn)
    .await
    .map_err(err_db)?;
    for row in &expired {
        let id: Uuid = row.get("id");
        let payload = serde_json::json!({ "mortgage_id": id, "to": "expired" });
        sentin8::bus::outbox::insert_outbox_row(
            &mut *conn,
            a.env_id(),
            "mortgages",
            "lend8:mortgages:mortgage:expired",
            &payload,
        )
        .await
        .map_err(|_| err_db(()))?;
    }
    conn.commit().await.map_err(err_db)?;
    Ok(Json(serde_json::json!({
        "schedule_type": schedule_type,
        "expired": expired.len(),
    })))
}

/// Map a deal row into its wire view.
fn row_to_mortgage(row: sqlx::postgres::PgRow) -> MortgageView {
    MortgageView {
        id: row.get("id"),
        broker_id: row.get("broker_id"),
        status: row.get("status"),
        closing_date: row.get("closing_date"),
        amount: row.get("amount"),
        ltv: row.get("ltv"),
        province: row.get("province"),
        municipality: row.get("municipality"),
        credit_score: row.get("credit_score"),
        income_yearly: row.get("income_yearly"),
        gds: row.get("gds"),
        tds: row.get("tds"),
    }
}

/// Set the transaction-local tenant context on a connection.
async fn set_tenant_context(
    conn: &mut sqlx::PgConnection,
    env_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT sentin8_set_tenant_context($1)")
        .bind(env_id)
        .execute(conn)
        .await
        .map(|_| ())
}

/// Map a database failure to a sanitized HTTP 500.
fn err_db<E>(_: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, "database error".into())
}

/// Authorize one mortgages action after identity verification.
async fn authorize(
    state: &AppState,
    headers: &HeaderMap,
    action: &str,
) -> Result<crate::auth::AuthContext, (StatusCode, String)> {
    let a = crate::auth::verify(&state.workload_registry, &state.config, headers).await?;
    crate::policy::require(
        &state.policy,
        &a,
        headers,
        sentin8::shield::EvalTarget::new(action),
    )
    .await?;
    Ok(a)
}

/// Liveness probe for Captain.
#[utoipa::path(
    get,
    path = "/v1/health",
    responses((status = 200, description = "Liveness", body = HealthBuild)),
    tag = "meta"
)]
pub async fn health() -> Json<HealthBuild> {
    Json(HealthBuild {
        status: "ok".into(),
        service: "mortgages".into(),
        version: sentin8::build_info::id(),
        build: sentin8::build_info::build_hash().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_matrix_is_pinned() {
        assert!(can_transition("draft", "posted"));
        assert!(!can_transition("draft", "active"));
        assert!(can_transition("posted", "active"));
        assert!(can_transition("posted", "expired"));
        assert!(can_transition("posted", "declined"));
        assert!(can_transition("posted", "cancelled"));
        assert!(can_transition("active", "completed"));
        assert!(can_transition("active", "declined"));
        assert!(can_transition("active", "cancelled"));
        assert!(!can_transition("active", "posted"));
        for terminal in TERMINAL_STATUSES {
            assert!(!can_transition(terminal, "posted"));
            assert!(!can_transition(terminal, "active"));
        }
    }

    fn deal() -> MortgageBody {
        MortgageBody {
            broker_id: Uuid::new_v4(),
            closing_date: chrono::Utc::now() + chrono::Duration::days(30),
            amount: 500_000.0,
            ltv: 80.0,
            province: "ON".into(),
            municipality: "Toronto".into(),
            credit_score: Some(720.0),
            income_yearly: Some(120_000.0),
            gds: Some(35.0),
            tds: Some(42.0),
        }
    }

    #[test]
    fn a_valid_deal_passes_validation() {
        assert!(validate_mortgage(&deal()).is_ok());
    }

    #[test]
    fn a_non_positive_amount_is_refused() {
        let mut d = deal();
        d.amount = 0.0;
        assert!(validate_mortgage(&d).is_err());
    }

    #[test]
    fn an_out_of_range_ltv_is_refused() {
        for bad in [-1.0, 100.1] {
            let mut d = deal();
            d.ltv = bad;
            assert!(validate_mortgage(&d).is_err(), "expected LTV {bad} refused");
        }
    }
}
