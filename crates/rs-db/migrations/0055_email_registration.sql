-- 2011's email registration: an account's contact address and its status,
-- as the 647 lobby shows them (the client's own values, proc script2999):
-- 0 Unregistered, 1 Pending Parental Confirmation, 2 Pending Confirmation,
-- 3 Registered, 4 No longer registered. The website's set_address.ws takes
-- an address and emails a code; enter_code.ws takes the address and the code.
--
-- Every account starts Unregistered, existing ones included: none has an
-- address yet (Tyler, 2026-12-01: "Start Unregistered").
ALTER TABLE account_details
    -- The registered address (status 3), as typed.
    ADD COLUMN email            TEXT,
    -- An address waiting for its code, and that code, hashed as passwords
    -- are, until it runs out.
    ADD COLUMN email_pending    TEXT,
    ADD COLUMN email_code_hash  TEXT,
    ADD COLUMN email_code_until TIMESTAMPTZ,
    -- When the last code was sent, so codes can't be sent over and over.
    ADD COLUMN email_code_sent  TIMESTAMPTZ;

ALTER TABLE account_details ALTER COLUMN email_status SET DEFAULT 0;
UPDATE account_details SET email_status = 0;
ALTER TABLE account_details
    ADD CONSTRAINT account_details_email_status CHECK (email_status BETWEEN 0 AND 4);

-- enter_code.ws finds a code by the address it was sent to.
CREATE INDEX account_details_email_pending ON account_details (lower(email_pending))
    WHERE email_pending IS NOT NULL;
