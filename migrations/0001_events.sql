-- The event log, the account summary read model and its checkpoint. Append-only: never edit a
-- migration once merged; change the schema with a new file (docs/persistence.md#migrations).
SET lock_timeout = '1s';
SET statement_timeout = '5s';

CREATE TABLE events (
    global_position bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    transaction_id xid8 NOT NULL DEFAULT pg_current_xact_id(),
    stream_id text NOT NULL,
    stream_version bigint NOT NULL,
    event_type text NOT NULL,
    event_version bigint NOT NULL,
    payload jsonb NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (stream_id, stream_version)
);

CREATE INDEX events_read_order ON events (transaction_id, global_position);

CREATE TABLE account_summaries (
    stream_id text PRIMARY KEY,
    position bigint NOT NULL,
    deposited numeric NOT NULL,
    withdrawn numeric NOT NULL,
    closed boolean NOT NULL
);

CREATE TABLE projection_checkpoints (
    name text PRIMARY KEY,
    last_transaction_id xid8 NOT NULL,
    last_position bigint NOT NULL
);

INSERT INTO projection_checkpoints (name, last_transaction_id, last_position)
VALUES ('account_summaries', '0', 0);
