# 1. One SQLite writer, several readers

**Status:** accepted

SQLite allows one writer at a time. With an ordinary connection pool, concurrent writes compete for
the lock and fail with `SQLITE_BUSY` under load.

We open two pools on the same file in WAL mode: one connection for writes, and four read-only
connections. Writes queue in order inside the process, reads never wait for them, and a repository
that writes through the wrong pool fails immediately.

The cost is that one slow write transaction delays all others, so transactions must stay short and
never span network calls.
