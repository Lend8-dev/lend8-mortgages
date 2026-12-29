<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Lend8:Mortgages
SPDX-License-Identifier: Apache-2.0
-->

# Lend8:Mortgages - mortgage deals: applicant, property and financing summaries and the deal lifecycle.

[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)

## 1. Summary

Mortgage deals: applicant, property and financing summaries and the deal lifecycle. The service owns the `mortgages` schema of the `lend8` database, the
`lend8:mortgages` service identity, and one PostgreSQL role (`lend8_mortgages_service`).

## 2. Motivation

A mortgage marketplace connects a borrower, a broker and a lender who each see
a different slice of the same deal. Keeping this slice behind one schema and
one service means its reads and writes are isolated, its invariants are checked
in one place, and its changes ride the Bus rather than a synchronous call.

## 3. Architecture & High-Level Design

```mermaid
graph TD
    Caller -->|"user token via BFF"| Svc[Lend8:Mortgages]
    Svc -->|"FORCE RLS / mortgages schema"| PG[(lend8 database)]
    Svc -->|"outbox / POST /v1/produce"| Bus[Sentin8:Bus]
    Svc -->|"POST /v1/audit"| Sys[Sentin8:Sys]
    Svc -->|"verify token"| Auth[Sentin8:Auth]
    Svc -->|"step-5 policy"| Shield[Shield]
```

The service owns no platform infrastructure. Identity, authorization, events,
storage, scheduling and notifications come from the Sentin8 platform services.

## 4. Key Traits and Data Structures

- Tables: `mortgages`.
- Every table carries forced row-level security on `env_id`.
- Every range or status rule lives in the handler validation and the schema
  CHECK constraints.

## 5. Internal Implementation & Invariants

- A deal starts `draft`; only `draft` may post, only `posted` may move to `active`, `expired`, `declined` or `cancelled`, and only `active` may move to `completed`, `declined` or `cancelled`.
- A terminal status (`completed`, `declined`, `expired`, `cancelled`) is final; re-posting is refused with `409`.
- Posting a deal writes `lend8:mortgages:mortgage:posted` to the outbox in the same transaction.
- A status change writes `lend8:mortgages:mortgage:status`; a terminal status settles active offers.
- The expiry sweep moves posted deals past their closing date to `expired` and writes `lend8:mortgages:mortgage:expired`.
- The amount must be positive and the LTV between 0 and 100.

## 6. Operations & Service Contracts

- `GET /v1/health` returns status, service name, version and build hash.
- `catalog.json` at the group root lists the service for the captain catalog.
- `service-registration.json` carries the service identity and telemetry
  property; the binary's `--print-registration` emits scopes, SQL migrations,
  PostgreSQL role, policy set, admin UI and OpenAPI for `sentin8-cli vertical
  init` and `vertical enroll`.

## 7. Development

Build through the group or service Makefile wrappers (`make build`,
`make test`, `make openapi`).

## 8. Unresolved Questions / Future Designs

- The exact provider integration for the related external account stays an
  operator choice resolved by credential reference.
