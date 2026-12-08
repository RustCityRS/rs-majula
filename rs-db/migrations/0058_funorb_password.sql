-- FunOrb logins (rs-funorb) use RuneScape accounts. A FunOrb game sends the
-- password in a lossy form (at most 20 characters, case folded, symbols all
-- one value: `Passwords::funorb_form`), so it can't be checked against
-- `password_hash`. A RuneScape login saves a hash of that form here.
ALTER TABLE players ADD COLUMN funorb_password_hash TEXT;

-- A new password makes the saved FunOrb form stale: drop it, so the old
-- password stops working on FunOrb, until the next RuneScape login saves the
-- new one.
CREATE FUNCTION players_clear_funorb_password() RETURNS trigger AS $$
BEGIN
    IF NEW.password_hash IS DISTINCT FROM OLD.password_hash
       AND NEW.funorb_password_hash IS NOT DISTINCT FROM OLD.funorb_password_hash THEN
        NEW.funorb_password_hash := NULL;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER players_clear_funorb_password
    BEFORE UPDATE OF password_hash ON players
    FOR EACH ROW EXECUTE FUNCTION players_clear_funorb_password();
