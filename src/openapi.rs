// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Lend8:Mortgages
// SPDX-License-Identifier: Apache-2.0

//! OpenAPI document for Lend8:Mortgages.

use crate::admin_ui;
use crate::handlers;
use utoipa::OpenApi;

/// The mortgages service's HTTP contract.
#[derive(OpenApi)]
#[openapi(
    paths(
        handlers::health,
        handlers::create_mortgage,
        handlers::list_mortgages,
        handlers::get_mortgage,
        handlers::post_mortgage,
        handlers::transition_status,
        handlers::run_schedule,
        admin_ui::get_admin_ui,
        admin_ui::admin_overview,
        admin_ui::admin_mortgages,
        admin_ui::admin_create_mortgage,
        admin_ui::admin_settings,
    ),
    components(schemas(
        handlers::HealthBuild,
        handlers::Address,
        handlers::Applicant,
        handlers::Asset,
        handlers::Liability,
        handlers::OtherIncome,
        handlers::ExistingMortgage,
        handlers::DownPayment,
        handlers::PropertyExpenses,
        handlers::Property,
        handlers::Rates,
        handlers::MortgageTypes,
        handlers::MortgageInsurance,
        handlers::RequestedMortgage,
        handlers::Applicants,
        handlers::Financing,
        handlers::Document,
        handlers::MortgageView,
        handlers::MortgageBody,
        handlers::StatusBody,
    )),
    tags(
        (name = "mortgages", description = "Lend8:Mortgages - mortgage deals and the lifecycle"),
        (name = "meta", description = "Liveness"),
        (name = "admin-ui", description = "SDUI admin UI"),
    )
)]
pub struct MortgagesOpenApi;
