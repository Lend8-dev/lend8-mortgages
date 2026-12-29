<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Lend8:Mortgages
SPDX-License-Identifier: Apache-2.0
-->

# Lend8:Mortgages - mortgage deals: applicant, property and financing summaries and the deal lifecycle.

Mortgage deals: applicant, property and financing summaries and the deal lifecycle.

## Use cases

- A deal starts `draft`; only `draft` may post, only `posted` may move to `active`, `expired`, `declined` or `cancelled`, and only `active` may move to `completed`, `declined` or `cancelled`.
- A terminal status (`completed`, `declined`, `expired`, `cancelled`) is final; re-posting is refused with `409`.
- Posting a deal writes `lend8:mortgages:mortgage:posted` to the outbox in the same transaction.
- A status change writes `lend8:mortgages:mortgage:status`; a terminal status settles active offers.
- The expiry sweep moves posted deals past their closing date to `expired` and writes `lend8:mortgages:mortgage:expired`.
- The amount must be positive and the LTV between 0 and 100.

## Full documentation

See [README.md](README.md), [DESIGN.md](DESIGN.md) and [BUSINESS.md](BUSINESS.md).
