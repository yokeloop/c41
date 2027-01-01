-- A visit without a cookie (some of Telegram's windows keep none): the page holds the key itself, and
-- pictures, which cannot carry a header, open with a second key that is good for nothing else.
alter table sessions add column view_hash bytea unique;
