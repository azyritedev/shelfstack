-- stores login cookies
CREATE TABLE cookies
(
    cookie_hash bytea PRIMARY KEY,
    member_id   TEXT REFERENCES members (id),
    created_at  TIMESTAMPTZ DEFAULT NOW() NOT NULL,
    sliding_expires_at TIMESTAMPTZ NOT NULL, -- updates each time user is active (implements idle timeout)
    fixed_expires_at  TIMESTAMPTZ                 NOT NULL -- absolute expiry
);