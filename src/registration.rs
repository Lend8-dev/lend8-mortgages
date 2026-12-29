// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Lend8:Mortgages
// SPDX-License-Identifier: Apache-2.0

//! Service self-registration data for Lend8:Mortgages (`DESIGN.md` §8).

use sentin8::registration::{
    AdminScope, AdminUi, AdminUiPage, ErrorCode, M2mGrant, PgRole, PolicySetDecl, Registration,
    ScheduleDecl, SqlMigration,
};

const PG_ROLES: &[PgRole] = &[PgRole {
    scope: "lend8:mortgages:read,lend8:mortgages:write",
    role: "lend8_mortgages_service",
    bypass_rls: false,
    database: "lend8",
    cross_schema_grants: &[],
}];

const M2M_GRANTS: &[M2mGrant] = &[
    M2mGrant {
        workload: "lend8:mortgages",
        scopes: &[
            "sentin8:bus:produce",
            "sentin8:bus:consume",
            "sentin8:stat:measure",
            "lend8:mortgages:admin",
        
            "sentin8:post:write",],
    },
    M2mGrant {
        workload: "mortgages",
        scopes: &[
            "sentin8:bus:produce",
            "sentin8:bus:consume",
            "sentin8:stat:measure",
            "lend8:mortgages:admin",
        ],
    },
    M2mGrant {
        workload: "mortgages-audit",
        scopes: &["sentin8:sys:audit:write"],
    },
    M2mGrant {
        workload: "lend8:mortgages-policy",
        scopes: &["sentin8:bus:consume", "sentin8:stat:measure"],
    },
    M2mGrant {
        workload: "mortgages-policy",
        scopes: &["sentin8:stat:measure"],
    },
    M2mGrant {
        workload: "lend8-mortgages-tls",
        scopes: &["sentin8:sys:instances:read"],
    },
    M2mGrant {
        workload: "sentin8:cron",
        scopes: &["lend8:mortgages:mortgages:write"],
    },
];

const ADMIN_SCOPES: &[AdminScope] = &[
    AdminScope::Typed {
        role: "lend8:mortgages:admin",
        scope: "lend8:mortgages:mortgages:read",
    },
    AdminScope::Typed {
        role: "lend8:mortgages:admin",
        scope: "lend8:mortgages:mortgages:write",
    },
];

const SCOPE_MIRROR_POLICIES: &str = "permit(principal, action == Action::\"lend8:mortgages:mortgages:read\", resource) when { principal.scopes.contains(\"lend8:mortgages:mortgages:read\") };\n\
permit(principal, action == Action::\"lend8:mortgages:mortgages:read\", resource) when { principal.scopes.contains(\"sentin8:sys:admin\") };\n\
permit(principal, action == Action::\"lend8:mortgages:mortgages:write\", resource) when { principal.scopes.contains(\"lend8:mortgages:mortgages:write\") };\n\
permit(principal, action == Action::\"lend8:mortgages:mortgages:write\", resource) when { principal.scopes.contains(\"sentin8:sys:admin\") };\n";

const ADMIN_UI_PAGES: &[AdminUiPage] = &[
    AdminUiPage {
        route: "overview",
        label: "Overview",
        ui_endpoint: "/v1/admin/ui/overview",
        data_endpoint: "/v1/admin/overview",
        icon: "0xe1b1",
    },
    AdminUiPage {
        route: "mortgages",
        label: "Mortgages",
        ui_endpoint: "/v1/admin/ui/mortgages",
        data_endpoint: "/v1/admin/mortgages",
        icon: "0xe8a1",
    },
    AdminUiPage {
        route: "mortgages/new",
        label: "New Mortgage",
        ui_endpoint: "/v1/admin/ui/mortgages/new",
        data_endpoint: "/v1/admin/mortgages",
        icon: "0xe148",
    },
    AdminUiPage {
        route: "settings",
        label: "Settings",
        ui_endpoint: "/v1/admin/ui/settings",
        data_endpoint: "/v1/admin/settings",
        icon: "0xe8b8",
    },
];

/// The admin UI page routes this service publishes (contract-test input).
#[allow(dead_code)]
pub fn admin_ui_pages() -> Vec<&'static str> {
    ADMIN_UI_PAGES.iter().map(|page| page.route).collect()
}

const POLICIES: &[PolicySetDecl] = &[PolicySetDecl {
    policy_set_name: "scope-mirror",
    description:
        "Action-granular scope permits for lend8:mortgages over the live effective scope set.",
    policies: SCOPE_MIRROR_POLICIES,
    schema: None,
    mode: "enforced",
    default_enabled: true,
}];

const ERROR_CODES: &[ErrorCode] = &[
    ErrorCode {
        enum_name: "Invalid",
        error_code: "lend8.mortgages.invalid",
        status_code: 400,
    },
    ErrorCode {
        enum_name: "NotFound",
        error_code: "lend8.mortgages.not_found",
        status_code: 404,
    },
    ErrorCode {
        enum_name: "Conflict",
        error_code: "lend8.mortgages.conflict",
        status_code: 409,
    },
];

const SCHEDULES: &[ScheduleDecl] = &[ScheduleDecl {
    schedule_type: "lend8-mortgages-expiry",
    cron_expression: "0 3 * * *",
    timezone: "UTC",
    target_config: "{\"internalPath\": \"/v1/internal\"}",
    max_retries: 3,
}];

const SQL_1_INIT: &str = include_str!("../sql/init.sql");

/// Static service identity used by registration and drift tests.
#[allow(dead_code)]
pub fn service_info() -> (&'static str, &'static str, &'static str, &'static str) {
    (
        "lend8:mortgages",
        "lend8-mortgages",
        "/v1/health",
        "/openapi.json",
    )
}

/// Print the registration JSON for a requested section.
pub fn print(section: Option<String>) -> anyhow::Result<()> {
    #[cfg(not(test))]
    let dump: fn() -> serde_json::Value = crate::OPENAPI_DUMP;
    #[cfg(test)]
    let dump: fn() -> serde_json::Value = || serde_json::Value::Null;

    let reg = Registration {
        service_type: "lend8:mortgages",
        subdomain: "lend8-mortgages",
        exposure: "internal",
        health_path: "/v1/health",
        admin_scopes: ADMIN_SCOPES,
        error_codes: ERROR_CODES,
        consent_providers: &[],
        consent_flows: &[],
        admin_ui: Some(AdminUi {
            label: "Mortgages",
            icon: "0xe8a1",
            service_flag: "lend8:mortgages",
            pages: ADMIN_UI_PAGES,
        }),
        sql_migrations: vec![SqlMigration {
            version: 1,
            name: "init",
            sql: SQL_1_INIT,
        }],
        pg_roles: PG_ROLES,
        policies: POLICIES,
        relations: &[],
        event_triggers: &[],
        schedules: SCHEDULES,
        audit_findings: None,
        service_actions: None,
        m2m_grants: Some(M2M_GRANTS),
        openapi_url: "/openapi.json",
        openapi: dump,
    };
    sentin8::registration::print_registration(section, &reg, dump)
}
