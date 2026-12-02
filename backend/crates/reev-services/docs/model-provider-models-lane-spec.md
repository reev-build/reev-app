# Models-lane spec: providerRuntime, providerProvisioningTarget, zcodeBuiltinRemoteConfig

Scope decision: these three modules are functional (not desktop-only), so per the
user's rule they are PORT candidates, but they assemble the `@zcode/provider` /
`@zcode/provider-node` registry crates, which live in the models lane (reev-models),
not in this hub tree. This document is the contract the models lane needs to port them.
Everything they consume from the services package is already ported in this lane
(deltas d26–d31); the lists below name those Rust counterparts.

## 1. providerRuntime.ts (224 lines)

What it is: in-process assembly of Provider Config + Registry + Facades.
`ProviderRuntime` owns `ProviderConfigRuntime`, `ProviderRegistryService`,
`IProviderSettingsService`, `IModelSelectionService`, plus an optional refreshable
`accountSource` (`EmptyAccountProviderConfigSource` fail-closes account providers from
the builtin snapshot via `createFailClosedAccountProviderConfigSnapshot`).

Needs from the models lane (not in hub):
- `ProviderConfigRuntime` / `createProviderConfigRuntime` (providerConfigRuntime.ts is
  also unported; it wraps the personal config repository + builtin revision tracking).
- `ProviderRegistryService` with `start()` / `refresh(reason)`.
- `ProviderSettingsFacade`, `createNodeModelSelectionFacade`,
  `NodeModelSelectionConfigRepository` from `@zcode/provider-node`.
- `createModelSelectionService` / `createProviderSettingsService` from
  providerFacadeServices.ts (unported; thin facade wiring over the registry).
- `createFailClosedAccountProviderConfigSnapshot` snapshot transform.

Hub inputs already ported:
- Settings mutation surface used by `createSettingsMutationTarget` maps to
  `provider_config.rs` (personal provider/model CRUD, draft save, reorder).
- Connectivity testing: `model_provider.rs` connectivity adapter
  (providerSettingsConnectivity.ts).
- Account source snapshots: `account_connection.rs` `AccountProviderConnectionResolver`
  (d31) produces the connection results the account source publishes; the fail-closed
  overlay (`access.entitled=false`) is the registry-side counterpart.

Auth wiring: none directly; the runtime only wires config/registry. Credential reads
happen through the sources below.

## 2. providerProvisioningTarget.ts (399 lines)

What it is: the target-environment half of host provisioning. Under a file lock on
`stateFilePath`, it (a) dedupes by `syncId` against a JSON state file
(`{schemaVersion, records: [{syncId, result}]}`, returns `already-applied` on a hit),
(b) validates the envelope (`providerProvisioningEnvelopeSchema`,
`validateCredentialEntries`), (c) applies, in order: settings update
(`providerFamilyDomain`, `providerFamilyConnectionSelections`,
`providerFamilyDomainUpdatedAt = max(Date.now(), before+1)` with compare-and-set on the
captured before-snapshot), oauth-session credentials, personal config layer update —
with a `rollback` pass over the captured before-state on any failure
(`target-write-failed`). Schema v1 accepts but deliberately ignores legacy account API
key fields (left in the old store so a sync cannot delete credentials shared with
other clients).

Needs from the models lane:
- `PersonalProviderConfigRepository` (personal config layer read/write) and
  `AccountProviderService` (from `@zcode/provider`; the same registry crate as above).
- `ProviderRuntime` (item 1) — `apply` calls `providerRuntime.start()` first.
- The provisioning envelope schema (`ProviderProvisioningEnvelope`,
  `ProviderProvisioningResult`, error codes) — defined in the provider crates.

Hub inputs already ported:
- Credential writes: `credential.rs` `CredentialService` (vault-backed
  `Cipher::from_secret` store); the source-side allowlist is
  `model_provider.rs` `PROVIDER_PROVISIONING_OAUTH_CREDENTIAL_KEYS` /
  `read_provisioning_credentials` / `list_provider_provisioning_credential_keys`
  (`oauth:*` + `zcodejwttoken` only).
- Settings CAS update: `settings.rs` settings store; the exact compare-and-set
  semantics above must be preserved.
- File lock + JSON state file: `fsutil.rs` `with_file_lock` + `atomic_write`
  (same primitives the original uses).

Auth wiring: credentials are written only from envelope entries with
`scope === "oauth-session"`; account API key entries are validated then ignored.

## 3. zcodeBuiltinRemoteConfig.ts (23 lines)

What it is: a one-function adapter. `fetchZCodeBuiltinRemoteRelease(options)` forwards
to `downloadZCodeBuiltinRelease` from `@zcode/provider-node`, injecting only the
network: `(url, init) => apiClient.request(url, init)`. URL construction, download
budgets and release validation are implemented solely in provider-node.

Needs from the models lane: `downloadZCodeBuiltinRelease` (provider-node). That crate
must be ported or exposed to the hub.

Hub inputs already ported: `HttpClient` (`oauth_providers.rs`) is the `apiClient`
equivalent — its `send_full(HttpRequest)` matches the `(url, init)` request shape;
`providers_api.rs` carries the endpoint-origin resolution. Once provider-node's
download function exists in Rust, this adapter is ~15 lines here.

## Suggested split

- Models lane: provider registry crates, `ProviderConfigRuntime`,
  `downloadZCodeBuiltinRelease`, provisioning envelope schemas,
  `PersonalProviderConfigRepository`, `AccountProviderService`,
  `createFailClosedAccountProviderConfigSnapshot`.
- Hub lane (this tree), after those land: the three adapters above, wired to
  `credential.rs`, `settings.rs`, `fsutil.rs`, `account_connection.rs` and
  `model_provider.rs` as named.
