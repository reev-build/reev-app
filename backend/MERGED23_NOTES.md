merged-23 applied since merged-22: services d5(+review-github)/d7(pairing)/d8/v4-workflow/share9/share10, warm, power, recall+doctor (tool mods only), recorder-ttfb (engine RequestRec fills 0 for now), engine overlay20/21/22, ws27->28 (hand-merged), data s1n->s1p, security delta, LMNO non-engine parts (publisher spill, NaN sorts, release profile, prop tests; SQLite trim keeps FTS5/JSON1).
Also applied (24+): engine overlay23, models overlay15, stress_hub. Earlier: ws29, services d9 (+F4/F5 http_routes, preview_origin), files d11/d12/d13. Pending: models overlay15 (needs engine overlay23), LMNO stress_hub.
merged-26: + models overlay16/17, engine overlay24/25/26 (rewinder+turn observer wired in reev-android inproc.rs via SnapshotRewinder::open_default(files_dir/snapshots)), delta P (bandwidth), probe assert 162.
merged-27: + services d10 (tls), workflow stage2, WS 32 (supersedes 30/31), engine overlay27, delta Q, files d14; wiring: device_store singleton (data_dir/devices.json) -> pairing + hc.devices, hc.log_dir=data_dir/seqlog, search paths under data_dir/search, ZCODE_DATA_BASE_DIR=files_dir.
merged-28 (UNVERIFIED tests): o36,s1t,s1u,d11-d17(svc),f15-f19,ws34,e19,e20,mo18-19,R,S,soak,bench
merged-29 (preservation cut): through o37,s1ae,f29,d26; build clean through s1ad
merged-30 preservation: o38,d27-d29(svc),f30,f31,s1af applied; build unknown for last batch
merged-31 preservation: o46,f36,mo23 applied; last confirmed green build after mo22+d34; tests core130 tools165 services572 data156
merged-32: o47,d36-d42(svc),mo24,ext rpc.rs restored from e20; green build through d41; tests proto197 hub26 android14 ext43 svc640 core130 tools165 data156 fts23 snap57 wf40
