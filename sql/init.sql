-- SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
-- SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
-- SPDX-FileCopyrightText: Copyright Contributors to the Lend8:Mortgages
-- SPDX-License-Identifier: Apache-2.0

-- Lend8:Mortgages - schema `mortgages`: mortgage deals and the deal
-- lifecycle. One deal is one row whose status moves through the lifecycle
-- matrix; a terminal status is final.

CREATE SCHEMA IF NOT EXISTS mortgages;

CREATE TABLE IF NOT EXISTS mortgages.mortgages (
    id              UUID NOT NULL,
    env_id          UUID NOT NULL,
    broker_id       UUID NOT NULL,
    brokerage       TEXT,
    status          TEXT NOT NULL DEFAULT 'draft'
                    CHECK (status IN ('draft','posted','active','completed','declined','expired','cancelled')),
    closing_date    TIMESTAMPTZ NOT NULL,
    amount          DOUBLE PRECISION NOT NULL CHECK (amount > 0),
    ltv             DOUBLE PRECISION NOT NULL CHECK (ltv >= 0 AND ltv <= 100),
    province        TEXT NOT NULL,
    municipality    TEXT NOT NULL,
    credit_score    DOUBLE PRECISION,
    income_yearly   DOUBLE PRECISION,
    gds             DOUBLE PRECISION,
    tds             DOUBLE PRECISION,
    applicants      JSONB NOT NULL DEFAULT '{}'::jsonb,
    property        JSONB NOT NULL DEFAULT '{}'::jsonb,
    financing       JSONB NOT NULL DEFAULT '{}'::jsonb,
    documents       JSONB NOT NULL DEFAULT '[]'::jsonb,
    notes           TEXT NOT NULL DEFAULT '',
    offer_count     BIGINT NOT NULL DEFAULT 0,
    match_count     BIGINT NOT NULL DEFAULT 0,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (env_id, id)
);
CREATE INDEX IF NOT EXISTS idx_mortgages_status ON mortgages.mortgages (env_id, status);
CREATE INDEX IF NOT EXISTS idx_mortgages_closing ON mortgages.mortgages (env_id, closing_date);
CREATE INDEX IF NOT EXISTS idx_mortgages_broker ON mortgages.mortgages (env_id, broker_id);

ALTER TABLE mortgages.mortgages ENABLE ROW LEVEL SECURITY;
ALTER TABLE mortgages.mortgages FORCE ROW LEVEL SECURITY;
CREATE POLICY mortgages_mortgages_tenant ON mortgages.mortgages
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

-- Local outbox (DBX producer path: written in the same transaction as the
-- domain change; the shell's relay drains it to Sentin8:Bus).
CREATE TABLE IF NOT EXISTS mortgages.outbox (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id              UUID NOT NULL,
    event_type          TEXT NOT NULL,
    stream_family       TEXT NOT NULL,
    payload             JSONB NOT NULL,
    publisher_id_token  TEXT,
    publisher_subject   TEXT,
    relayed             BOOLEAN NOT NULL DEFAULT false,
    relayed_at          TIMESTAMPTZ,
    relay_attempts      INTEGER NOT NULL DEFAULT 0,
    next_retry_at       TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_mortgages_outbox_unrelayed
    ON mortgages.outbox (created_at) WHERE relayed = false;
ALTER TABLE mortgages.outbox ENABLE ROW LEVEL SECURITY;
ALTER TABLE mortgages.outbox FORCE ROW LEVEL SECURITY;
CREATE POLICY mortgages_outbox_select ON mortgages.outbox FOR SELECT
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
CREATE POLICY mortgages_outbox_insert ON mortgages.outbox FOR INSERT
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());
CREATE POLICY mortgages_outbox_update ON mortgages.outbox FOR UPDATE
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

CREATE OR REPLACE FUNCTION mortgages.mortgages_notify_outbox() RETURNS TRIGGER
LANGUAGE plpgsql AS $fn$
BEGIN
    PERFORM pg_notify('mortgages_outbox_changed', '');
    RETURN NEW;
END;
$fn$;
DROP TRIGGER IF EXISTS mortgages_outbox_notify ON mortgages.outbox;
CREATE TRIGGER mortgages_outbox_notify AFTER INSERT ON mortgages.outbox
    FOR EACH ROW EXECUTE FUNCTION mortgages.mortgages_notify_outbox();

-- Local audit spill journal (pushed to Sentin8:Sys by the shell).
CREATE TABLE IF NOT EXISTS mortgages.audit_journal (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    env_id          UUID NOT NULL,
    action          TEXT NOT NULL,
    target_resource_type TEXT,
    target_resource_id    TEXT,
    actor_user_id   TEXT,
    actor_subject_type TEXT,
    severity        TEXT NOT NULL DEFAULT 'info',
    correlation_id  TEXT,
    before_state    JSONB,
    after_state     JSONB,
    details         JSONB,
    pushed          BOOLEAN NOT NULL DEFAULT false,
    pushed_at       TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_mortgages_audit_journal_unpushed
    ON mortgages.audit_journal (created_at) WHERE pushed = false;
ALTER TABLE mortgages.audit_journal ENABLE ROW LEVEL SECURITY;
ALTER TABLE mortgages.audit_journal FORCE ROW LEVEL SECURITY;
CREATE POLICY mortgages_audit_journal_dml ON mortgages.audit_journal
    USING (sentin8_context_initialized() AND env_id = sentin8_current_env_id())
    WITH CHECK (sentin8_context_initialized() AND env_id = sentin8_current_env_id());

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'lend8_mortgages_service') THEN
        ALTER ROLE lend8_mortgages_service SET search_path = mortgages, public;
        GRANT USAGE ON SCHEMA mortgages TO lend8_mortgages_service;
        GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA mortgages TO lend8_mortgages_service;
        GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA mortgages TO lend8_mortgages_service;
    END IF;
END $$;
