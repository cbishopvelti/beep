-- The tables the phone syncs, run by the server's migration and by the phone
-- (android/src/server.rs includes this file). A client replica and the hub
-- match tables by column ids, which come from the order of these CREATE
-- statements: change the schema only by adding a new file with new columns at
-- the end, never by editing this one. Each statement ends with ";" at the end
-- of a line, so both sides can split them there.
--
-- A result, as the phone's results.json has it (android/src/store.rs). Its id
-- is made from the account and `f` (Beep.Results.id/2, server::result_id on
-- the phone), so two phones that have the same result write the same row.
-- Each column merges on its own (last writer wins), so a note typed on one
-- phone and a score edited on another both stay.
--
--   f        the log's file name: beeptest.<start s>.csv (the watch's) or
--            beepphone.<start s>.csv (a test the phone ran alone)
--   t        when the test started, ms since 1970 (for ordering)
--   entry    the result as recorded, the JSON the phone keeps (f, t, m, p,
--            l, s, d, dur, max, avg and the rest), without the phone's own
--            fields below
--   el, es   the edited level and shuttle, null when the score isn't edited
--   note     the note typed on the phone, null for none
--   log      the heart rate log, the watch's CSV, null until it has arrived
--   deleted  deleted on a phone or the website: a tombstone, kept for good
CREATE TABLE IF NOT EXISTS results (
    id uuid PRIMARY KEY,
    owner_id uuid NOT NULL,
    f text NOT NULL,
    t int8 NOT NULL,
    entry text NOT NULL,
    el int4,
    es int4,
    note text,
    log text,
    deleted bool NOT NULL DEFAULT false
) WITH (consistency = 'available', replicas = 3);
