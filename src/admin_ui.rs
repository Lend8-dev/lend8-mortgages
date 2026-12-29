// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Lend8:Mortgages
// SPDX-License-Identifier: Apache-2.0

//! Lend8:Mortgages operator surface - SDUI page and data definitions
//! (`DESIGN.md` §4).

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use sentin8::sdui::page::{AdminPage, AdminUiPage};
use sentin8::sdui::response::AdminUiResponse;
use sentin8::sdui::widget::{
    FormFieldType, FormMethod, SduiWidget, TextAlign, WidgetCard, WidgetDataTable,
    WidgetDataTableColumn, WidgetForm, WidgetFormField, WidgetText, WidgetTextType,
};
use sqlx::Row;
use uuid::Uuid;

use crate::handlers::AppState;

/// Scopes that may open the mortgages operator surface.
const READ_SCOPES: &[&str] = &[
    "lend8:mortgages:mortgages:read",
    "lend8:mortgages:mortgages:write",
];

/// Authorize any one of the given Shield actions after identity verification.
async fn authorize_any(
    state: &AppState,
    headers: &HeaderMap,
    actions: &[&str],
) -> Result<crate::auth::AuthContext, (StatusCode, String)> {
    let a = crate::auth::verify(&state.workload_registry, &state.config, headers).await?;
    let mut last = None;
    for action in actions {
        match crate::policy::require(
            &state.policy,
            &a,
            headers,
            sentin8::shield::EvalTarget::new(*action),
        )
        .await
        {
            Ok(_) => return Ok(a),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or((
        StatusCode::FORBIDDEN,
        "missing a lend8:mortgages read scope".into(),
    )))
}

fn db_err() -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, "database error".into())
}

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

fn text_value(value: &serde_json::Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn float_value(value: &serde_json::Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
}

fn col(key: &str, label: &str, sortable: bool) -> WidgetDataTableColumn {
    WidgetDataTableColumn {
        key: key.into(),
        label: label.into(),
        sortable,
        width: None,
        format: None,
    }
}

fn table(columns: Vec<WidgetDataTableColumn>, endpoint: &str, empty: &str) -> SduiWidget {
    SduiWidget::DataTable(WidgetDataTable {
        columns,
        data_endpoint: endpoint.into(),
        sortable: true,
        filterable: true,
        page_size: 50,
        empty_message: Some(empty.into()),
        row_link: None,
        row_actions: vec![],
    })
}

fn card(title: &str, body: &str) -> SduiWidget {
    SduiWidget::Card(WidgetCard {
        title: Some(title.into()),
        subtitle: None,
        children: vec![SduiWidget::Text(WidgetText {
            text: body.into(),
            text_type: WidgetTextType::Body,
            align: TextAlign::Left,
            max_lines: None,
        })],
        actions: vec![],
    })
}

fn form_field(
    key: &str,
    label: &str,
    field_type: FormFieldType,
    required: bool,
    placeholder: Option<&str>,
    help_text: Option<&str>,
) -> WidgetFormField {
    WidgetFormField {
        key: key.into(),
        label: label.into(),
        field_type,
        required,
        placeholder: placeholder.map(Into::into),
        default_value: None,
        options: None,
        validation: None,
        width: None,
        help_text: help_text.map(Into::into),
        visible_if: None,
    }
}

/// Resolve one admin page definition, or `None` for an unknown route.
pub fn page_definition(page: &str) -> Option<AdminUiPage> {
    match page {
        "overview" => Some(
            AdminPage::new("Mortgages Overview")
                .widget(card(
                    "Mortgage deals",
                    "Lend8:Mortgages keeps one record per deal. A deal starts draft and moves \
                 through posted, active and a terminal status; a posted deal past its closing \
                 date expires.",
                ))
                .widget(table(
                    vec![col("metric", "Metric", true), col("value", "Value", true)],
                    "/overview",
                    "No mortgage activity yet.",
                ))
                .build(),
        ),
        "mortgages" => Some(
            AdminPage::new("Mortgages")
                .widget(card(
                    "Deal records",
                    "Every deal carries its lifecycle status, closing date, request amount and \
                 loan-to-value ratio. A terminal status is final.",
                ))
                .widget(table(
                    vec![
                        col("province", "Province", true),
                        col("municipality", "Municipality", true),
                        col("amount", "Amount", true),
                        col("ltv", "LTV", true),
                        col("status", "Status", true),
                        col("closing_date", "Closing", true),
                    ],
                    "/mortgages",
                    "No deals recorded yet.",
                ))
                .build(),
        ),
        "mortgages/new" => Some(
            AdminPage::new("New Mortgage")
                .widget(card(
                    "Deal entry",
                    "Create a draft deal. The deal is not matched against criteria until it \
                 is posted through the deal post endpoint.",
                ))
                .widget(SduiWidget::Form(WidgetForm {
                    fields: vec![
                        form_field(
                            "broker_id",
                            "Broker identifier",
                            FormFieldType::Text,
                            true,
                            Some("00000000-0000-0000-0000-000000000001"),
                            None,
                        ),
                        form_field(
                            "closing_date",
                            "Closing date",
                            FormFieldType::Date,
                            true,
                            Some("2027-06-30"),
                            None,
                        ),
                        form_field(
                            "amount",
                            "Amount",
                            FormFieldType::Decimal,
                            true,
                            Some("500000"),
                            None,
                        ),
                        form_field(
                            "ltv",
                            "LTV",
                            FormFieldType::Decimal,
                            true,
                            Some("80"),
                            None,
                        ),
                        form_field(
                            "province",
                            "Province",
                            FormFieldType::Text,
                            true,
                            Some("ON"),
                            None,
                        ),
                        form_field(
                            "municipality",
                            "Municipality",
                            FormFieldType::Text,
                            true,
                            Some("Toronto"),
                            None,
                        ),
                    ],
                    submit_endpoint: "/v1/admin/mortgages".into(),
                    submit_label: "Create deal".into(),
                    cancel_label: "Cancel".into(),
                    method: FormMethod::Post,
                }))
                .build(),
        ),
        "settings" => Some(
            AdminPage::new("Mortgages Settings")
                .widget(card(
                    "Mortgage posture",
                    "A deal moves only through the lifecycle matrix: draft to posted, posted \
                 to active, active to a terminal status. A terminal status allows no transition.",
                ))
                .widget(table(
                    vec![col("key", "Setting", true), col("value", "Value", false)],
                    "/settings",
                    "No settings.",
                ))
                .build(),
        ),
        _ => None,
    }
}

/// `GET /v1/admin/ui/{page}` - SDUI page definitions for the mortgages surface.
///
/// # Errors
/// Returns `403` when the caller holds no mortgages read scope and `404` for an
/// unknown page route.
#[utoipa::path(
    get,
    path = "/v1/admin/ui/{page}",
    params(("page" = String, Path, description = "Admin UI page route")),
    responses(
        (status = 200, description = "SDUI page definition", body = sentin8::sdui::AdminUiResponse),
        (status = 403, description = "Caller lacks a lend8:mortgages read scope"),
        (status = 404, description = "Unknown page")
    ),
    security(("lend8:mortgages:mortgages:read" = [])),
    tag = "admin-ui"
)]
pub async fn get_admin_ui(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<String>,
) -> Result<Json<AdminUiResponse>, (StatusCode, String)> {
    let _ = authorize_any(&state, &headers, READ_SCOPES).await?;
    let Some(def) = page_definition(&page) else {
        return Err((
            StatusCode::NOT_FOUND,
            format!("Unknown admin UI page: {page}"),
        ));
    };
    Ok(Json(AdminUiResponse::page(def)))
}

/// `GET /v1/admin/overview` - the deal counters.
#[utoipa::path(
    get,
    path = "/v1/admin/overview",
    responses(
        (status = 200, description = "Overview metrics"),
        (status = 403, description = "Caller lacks a lend8:mortgages read scope")
    ),
    security(("lend8:mortgages:mortgages:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let env_id = a.env_id();
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, env_id)
        .await
        .map_err(|_| db_err())?;
    let metrics: Vec<(&str, &str)> = vec![
        (
            "Deals",
            "SELECT count(*)::BIGINT FROM mortgages.mortgages WHERE env_id = $1",
        ),
        (
            "Drafts",
            "SELECT count(*)::BIGINT FROM mortgages.mortgages WHERE env_id = $1 AND status = 'draft'",
        ),
        (
            "Posted",
            "SELECT count(*)::BIGINT FROM mortgages.mortgages WHERE env_id = $1 AND status = 'posted'",
        ),
        (
            "Active",
            "SELECT count(*)::BIGINT FROM mortgages.mortgages WHERE env_id = $1 AND status = 'active'",
        ),
    ];
    let mut rows = Vec::with_capacity(metrics.len());
    for (metric, sql) in metrics {
        let value: i64 = sqlx::query_scalar(sql)
            .bind(env_id)
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| db_err())?;
        rows.push(serde_json::json!({ "id": metric, "metric": metric, "value": value }));
    }
    conn.commit().await.map_err(|_| db_err())?;
    Ok(Json(serde_json::Value::Array(rows)))
}

/// `GET /v1/admin/mortgages` - the deal rows.
#[utoipa::path(
    get,
    path = "/v1/admin/mortgages",
    responses(
        (status = 200, description = "Mortgages"),
        (status = 403, description = "Caller lacks a lend8:mortgages read scope")
    ),
    security(("lend8:mortgages:mortgages:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_mortgages(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let env_id = a.env_id();
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, env_id)
        .await
        .map_err(|_| db_err())?;
    let rows = sqlx::query(
        "SELECT id, province, municipality, amount, ltv, status, closing_date, brokerage \
         FROM mortgages.mortgages WHERE env_id = $1 ORDER BY updated_at DESC LIMIT 200",
    )
    .bind(env_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| db_err())?;
    conn.commit().await.map_err(|_| db_err())?;
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let id: Uuid = row.get("id");
            serde_json::json!({
                "id": id.to_string(),
                "province": row.get::<String, _>("province"),
                "municipality": row.get::<String, _>("municipality"),
                "amount": row.get::<f64, _>("amount"),
                "ltv": row.get::<f64, _>("ltv"),
                "status": row.get::<String, _>("status"),
                "closing_date": row.get::<chrono::DateTime<chrono::Utc>, _>("closing_date").to_rfc3339(),
            })
        })
        .collect();
    Ok(Json(serde_json::Value::Array(out)))
}

/// `POST /v1/admin/mortgages` - create a draft deal from the SDUI form.
#[utoipa::path(
    post,
    path = "/v1/admin/mortgages",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Redirect to mortgages"),
        (status = 400, description = "Invalid form input"),
        (status = 403, description = "Caller lacks lend8:mortgages:mortgages:write")
    ),
    security(("lend8:mortgages:mortgages:write" = [])),
    tag = "admin-ui"
)]
pub async fn admin_create_mortgage(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<AdminUiResponse>, (StatusCode, String)> {
    let _ = authorize_any(&state, &headers, &["lend8:mortgages:mortgages:write"]).await?;
    let broker_raw = text_value(&body["broker_id"])
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "broker_id is required".to_string()))?;
    let broker_id = Uuid::parse_str(&broker_raw)
        .map_err(|_| (StatusCode::BAD_REQUEST, "broker_id must be a UUID".to_string()))?;
    let closing_raw = text_value(&body["closing_date"])
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "closing_date is required".to_string()))?;
    let closing_date = chrono::DateTime::parse_from_rfc3339(&closing_raw)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .or_else(|_| {
            chrono::NaiveDate::parse_from_str(&closing_raw, "%Y-%m-%d")
                .map(|d| d.and_hms_opt(0, 0, 0).expect("midnight").and_utc())
        })
        .map_err(|_| {
            (
                StatusCode::BAD_REQUEST,
                "closing_date must be an RFC 3339 date or YYYY-MM-DD".to_string(),
            )
        })?;
    let request = crate::handlers::MortgageBody {
        broker_id,
        closing_date,
        amount: float_value(&body["amount"])
            .ok_or_else(|| (StatusCode::BAD_REQUEST, "amount is required".to_string()))?,
        ltv: float_value(&body["ltv"])
            .ok_or_else(|| (StatusCode::BAD_REQUEST, "ltv is required".to_string()))?,
        province: text_value(&body["province"])
            .ok_or_else(|| (StatusCode::BAD_REQUEST, "province is required".to_string()))?,
        municipality: text_value(&body["municipality"])
            .ok_or_else(|| (StatusCode::BAD_REQUEST, "municipality is required".to_string()))?,
        brokerage: text_value(&body["brokerage"]),
        applicants: Some(crate::handlers::Applicants {
            applicants: vec![crate::handlers::Applicant {
                name: text_value(&body["applicant_name"]),
                credit_score: float_value(&body["credit_score"]),
                income_yearly: float_value(&body["income_yearly"]),
                gds: float_value(&body["gds"]),
                tds: float_value(&body["tds"]),
                ..Default::default()
            }],
            ..Default::default()
        }),
        property: Some(crate::handlers::Property {
            property_type: text_value(&body["property_type"]),
            value: float_value(&body["property_value"]),
            ..Default::default()
        }),
        financing: Some(crate::handlers::Financing {
            requested_mortgage: Some(crate::handlers::RequestedMortgage {
                purpose: text_value(&body["purpose"]),
                amount: float_value(&body["amount"]),
                ltv: float_value(&body["ltv"]),
                ..Default::default()
            }),
            ..Default::default()
        }),
        documents: None,
        notes: text_value(&body["notes"]),
    };
    let _ = crate::handlers::create_mortgage(State(state), headers, Json(request)).await?;
    Ok(Json(AdminUiResponse::redirect("mortgages")))
}

/// `GET /v1/admin/settings` - the mortgages posture rows.
#[utoipa::path(
    get,
    path = "/v1/admin/settings",
    responses(
        (status = 200, description = "Settings"),
        (status = 403, description = "Caller lacks a lend8:mortgages read scope")
    ),
    security(("lend8:mortgages:mortgages:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let rows = vec![
        serde_json::json!({
            "id": "environment",
            "key": "Environment",
            "value": a.env_id().to_string(),
        }),
        serde_json::json!({
            "id": "lifecycle",
            "key": "Lifecycle",
            "value": "draft -> posted -> active -> completed, declined, expired or cancelled",
        }),
        serde_json::json!({
            "id": "expiry",
            "key": "Expiry sweep",
            "value": "a posted deal past its closing date expires on the schedule",
        }),
    ];
    Ok(Json(serde_json::Value::Array(rows)))
}
