# reev-fts hub API (channel `search`)

Entry point: `reev_fts::hub::Hub::call(method, &params_json) -> Result<Value, HubError>`.
`HubError::to_json()` gives `{code, message, details?}`. Codes: bad_params, unknown_method, no_cli_store,
cli_store, not_found, bad_export, secrets_found, internal.
`reev_fts::hub::METHODS` is the machine-readable signature list (name, params, result).
Params and results use camelCase. All offsets are UTF-16 code units.

Config: `HubConfig { fts_db, cli_db: Option, export_dir, backup_dir }`. The CLI db is opened read-only
only inside `search.sync`. File names are bare names (letters, digits, . _ -; no leading dot); `.reevx`
and `.sqlite` are appended when missing.

Methods: see METHODS in src/hub.rs (search.messages, search.sessions, search.findInSession, search.sync,
search.status, export.create, export.import, export.list, backup.create).

Export secret policy (`export.create.secrets`): `block` (default, writes nothing, reports where),
`redactLines`, `excludeMessages`, `allow` (explicit). backup.create copies the whole index and is not
scanned: keep it on the device.

## search.messages additions (s1o)
Optional params: `rank` ("relevance" default | "recent") and `scanCap` (int, ranks only the newest N matches; ignored with "recent"). Unknown `rank` values return `bad_params`. Existing callers are unaffected. The Rust-side `FtsIndex::search_adaptive` (exact when the match count is at most the cap, else recent) is not exposed as a hub method yet.
