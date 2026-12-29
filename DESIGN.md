<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Lend8:Mortgages
SPDX-License-Identifier: Apache-2.0
-->

# Lend8:Mortgages - Detailed Design Document

## 1. Scope & Context

The service owns the `mortgages` schema of the `lend8` database and the
`lend8:mortgages` service identity. It owns no platform infrastructure and no
other service's tables.

```mermaid
graph TD
    Caller -->|"user token via BFF"| Svc[Lend8:Mortgages]
    Svc -->|"FORCE RLS / mortgages schema"| PG[(lend8 database)]
    Svc -->|"outbox / POST /v1/produce"| Bus[Sentin8:Bus]
    Svc -->|"POST /v1/audit"| Sys[Sentin8:Sys]
    Svc -->|"verify token"| Auth[Sentin8:Auth]
    Svc -->|"step-5 policy"| Shield[Shield]
```

## 2. Runtime Architecture

- Listen port from `LEND8_MORTGAGES_PORT`; DSN from
  `LEND8_MORTGAGES_DATABASE_URL`.
- Boots on the platform `sentin8::shell`.
- Every mutating handler opens a transaction, sets the tenant context, writes
  the domain row, writes the outbox row and writes the audit event, then
  commits.

## 3. Data Model

`mortgages.mortgages` is keyed by `(env_id, id)` and indexed on `(env_id, status)`,
`(env_id, closing_date)` and `(env_id, broker_id)`.

Every table enables and forces row-level security on `env_id`; the handler
sets `sentin8_set_tenant_context($1)` on the transaction before the first
query.

## 4. API Surface

| Route | Purpose | Scope |
|---|---|---|
| `POST /v1/mortgages` | Create a draft deal | `lend8:mortgages:mortgages:write` |
| `GET /v1/mortgages` | List deals (status filter) | `lend8:mortgages:mortgages:read` |
| `GET /v1/mortgages/{id}` | Read one deal | `lend8:mortgages:mortgages:read` |
| `POST /v1/mortgages/{id}/post` | Post a draft deal | `lend8:mortgages:mortgages:write` |
| `POST /v1/mortgages/{id}/status` | Move a deal to a new status | `lend8:mortgages:mortgages:write` |
| `POST /v1/internal/schedules/run` | Closing-date expiry sweep | `lend8:mortgages:mortgages:write` |

### Operator surface (SDUI)

| Page | Purpose |
|---|---|
| `overview` |
| `mortgages` |
| `mortgages/new` |
| `settings` |

Each page is served at `GET /v1/admin/ui/{page}`; its data endpoint is served
at `/v1/admin{endpoint}` and its form submit at `/v1/admin/{resource}`.

### Emitted events

| Event | Fires when |
|---|---|
| `lend8:mortgages:mortgage:posted` | A deal moves from draft to posted |
| `lend8:mortgages:mortgage:status` | A deal changes status |
| `lend8:mortgages:mortgage:expired` | A posted deal passes its closing date |

## 5. Cross-Cutting Concerns

### Authentication

Every handler verifies the bearer token (or resolves a certificate workload
identity for M2M) then evaluates the Shield policy action for the resource. A
missing scope is `403`; a missing or invalid token is `401`.

### Tenant isolation

Every table enables and forces row-level security on `env_id`; the handler
sets the tenant context and binds `env_id` explicitly in every statement.

### Audit

Every mutating handler writes an audit event in the same transaction. The
shell pushes pending journal rows to `Sentin8:Sys` and retries on failure.

### Health and readiness

`/v1/health` returns status, service name, version and build hash.

## 6. Failure Modes & Recovery

| Situation | Behavior |
|---|---|
| Bus outage | Outbox rows persist and relay retries; no event is lost |
| Sys audit outage | Journal rows persist and the push loop retries |
| Database outage | Handler returns 500; no partial write survives the transaction |

## 7. Concurrency & Performance Model

- Reads are bounded (`LIMIT 200`) and indexed on the entity key.
- Mutating writes lock the target row (`FOR UPDATE`) where a transition is
  checked before it is applied.

## 8. Invariants, Insecure-Defaults Rejected, Unsafe Rationale

- A deal starts `draft`; only `draft` may post, only `posted` may move to `active`, `expired`, `declined` or `cancelled`, and only `active` may move to `completed`, `declined` or `cancelled`.
- A terminal status (`completed`, `declined`, `expired`, `cancelled`) is final; re-posting is refused with `409`.
- Posting a deal writes `lend8:mortgages:mortgage:posted` to the outbox in the same transaction.
- A status change writes `lend8:mortgages:mortgage:status`; a terminal status settles active offers.
- The expiry sweep moves posted deals past their closing date to `expired` and writes `lend8:mortgages:mortgage:expired`.
- The amount must be positive and the LTV between 0 and 100.

## 9. Testing Strategy

- Unit tests pin the validation and rule set.
- Contract tests pin the SDUI surface and the OpenAPI document.
- The end-to-end suite drives the browser through the BFF proxy only.

## 10. Open Questions

- The provider integration for the related external account stays an operator
  choice resolved by credential reference.
