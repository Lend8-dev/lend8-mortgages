<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Lend8:Mortgages
SPDX-License-Identifier: Apache-2.0
-->

# Lend8:Mortgages - Business Requirements & Functionality

> Audience: product owners and business analysts. See [architecture](README.md)
> and [detailed design](DESIGN.md).

## 1. Business Purpose

Mortgage deals: applicant, property and financing summaries and the deal lifecycle.

## 2. Business Scope (What the service Provides)

- A deal starts `draft`; only `draft` may post, only `posted` may move to `active`, `expired`, `declined` or `cancelled`, and only `active` may move to `completed`, `declined` or `cancelled`.
- A terminal status (`completed`, `declined`, `expired`, `cancelled`) is final; re-posting is refused with `409`.
- Posting a deal writes `lend8:mortgages:mortgage:posted` to the outbox in the same transaction.
- A status change writes `lend8:mortgages:mortgage:status`; a terminal status settles active offers.
- The expiry sweep moves posted deals past their closing date to `expired` and writes `lend8:mortgages:mortgage:expired`.
- The amount must be positive and the LTV between 0 and 100.

## 3. Business Capabilities

| Capability | Business rule |
|---|---|
| A deal starts `draft`; only `draft` may post, only `posted` may move to `active`, `expired`, `declined` or `cancelled`, and only `active` may move to `completed`, `declined` or `cancelled`. |
| A terminal status (`completed`, `declined`, `expired`, `cancelled`) is final; re-posting is refused with `409`. |
| Posting a deal writes `lend8:mortgages:mortgage:posted` to the outbox in the same transaction. |
| A status change writes `lend8:mortgages:mortgage:status`; a terminal status settles active offers. |
| The expiry sweep moves posted deals past their closing date to `expired` and writes `lend8:mortgages:mortgage:expired`. |
| The amount must be positive and the LTV between 0 and 100.

## 4. Business Events (Outbound)

| Event | Fires when |
|---|---|
| `lend8:mortgages:mortgage:posted` | A deal moves from draft to posted |
| `lend8:mortgages:mortgage:status` | A deal changes status |
| `lend8:mortgages:mortgage:expired` | A posted deal passes its closing date |

## 5. Business Rules & Invariants

- A deal starts `draft`; only `draft` may post, only `posted` may move to `active`, `expired`, `declined` or `cancelled`, and only `active` may move to `completed`, `declined` or `cancelled`.
- A terminal status (`completed`, `declined`, `expired`, `cancelled`) is final; re-posting is refused with `409`.
- Posting a deal writes `lend8:mortgages:mortgage:posted` to the outbox in the same transaction.
- A status change writes `lend8:mortgages:mortgage:status`; a terminal status settles active offers.
- The expiry sweep moves posted deals past their closing date to `expired` and writes `lend8:mortgages:mortgage:expired`.
- The amount must be positive and the LTV between 0 and 100.

## 6. Target-User Roles & Use Cases

| Role | Use case |
|---|---|
| Mortgage broker | Uses the deal, offer and amendment surfaces |
| Mortgage lender | Uses the criteria and offer surfaces |
| Compliance reviewer | Reviews records through the operator surface |
| Marketplace administrator | Monitors the service through the operator surface |

## 7. KPIs / Success Criteria

- Every mutating write commits the domain row, the outbox row and the audit
  event in one transaction.
- Every tenant row is isolated by forced row-level security.
- Every operator page resolves and reads a served data endpoint.

## 8. Dependencies & Reliance on Other Services

| Dependency | Purpose |
|---|---|
| Sentin8:Auth | Token verification and workload identity |
| Shield | Authorization decisions per action |
| Sentin8:Bus | Event transport for this service's domain events |
| Sentin8:Cron | Scheduled sweeps where the service declares one |
| Sentin8:Storage | Attached documents where the service references objects |
| Sentin8:Post | Notification delivery where the service requests one |
| Sentin8:BFF | Ingress for the Flutter apps |

## 9. Acceptance Criteria

- Every documented route enforces its scope and tenant isolation.
- Every emitted event is written to the outbox in the same transaction as the
  domain change.
- Every operator page resolves and reads a served data endpoint.

## 10. Open Business Questions

- Which external provider accounts are in scope for the first production
  tenant.
