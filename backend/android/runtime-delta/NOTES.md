# Android R&D notes (delta). Sources: developer.android.com FGS service-types, FGS timeouts, Doze/App Standby docs. Nothing built or run on a device.

## Foreground service type
- Android 14+ (API 34): every FGS must declare a type in the manifest plus FOREGROUND_SERVICE_<TYPE> permission.
- Candidate types: dataSync (has a 6 h per 24 h cap on Android 15+ when backgrounded, and cannot start from BOOT_COMPLETED) vs specialUse (no cap per docs; needs the PROPERTY_SPECIAL_USE_FGS_SUBTYPE text, reviewed in Play Console, free-form). remoteMessaging is for device-to-device text transfer, not a fit. Recommend specialUse for the hub runtime; fallback dataSync with onTimeout -> stopSelf and "resume" notification. Play review outcome is a risk (unverified).
- Start the service only from a user-visible action (app in foreground); background FGS starts are restricted since Android 12.

## Doze / battery optimization
- Docs: Doze/Standby defer network and jobs for apps not in the foreground. An app with a process in the foreground, including a foreground service, is not restricted (doze-standby doc, "process currently in the foreground, either as an activity or foreground service"). OEM task killers (Xiaomi/Samsung/Huawei) can still kill it: must test on real devices. Unverified on hardware.
- Don't request ignore-battery-optimizations by default (Play policy prohibits unless core function breaks). Provide a settings link in an "if runs stop in background" help item.
- When no run is active and no client connected: stop the service (battery). While active: server keepalive 15 s -> 30-60 s when app is backgrounded (see resilience spec).
- High-priority FCM is the only supported wake from Doze when the service is not running; needed for "approval needed while app dead". Needs a push relay (or UnifiedPush); design item, not in this delta.

## In-process vs separate service process
- Recommend in-process (current JNI design): one process, token never crosses IPC, no AIDL, simplest handoff, crash of hub takes UI down (acceptable; UI auto-reconnects).
- Separate `android:process=":hub"`: isolates crashes and memory, lets the UI process be killed while hub lives (Android kills UI process first anyway), but needs a bound-service/Messenger for the token and doubles memory. Revisit if OOM kills of the UI show up.

## Notification channels
- reev-run (LOW, ongoing, with Stop action), reev-approval (HIGH, heads-up; VISIBILITY_PRIVATE, generic text), reev-done (DEFAULT). Channels are user-controllable, so the app must handle POST_NOTIFICATIONS denied (fallback: in-app badge on foreground).
- Notifications must not contain secrets, commands or URLs from untrusted content.

## Port/token handoff
- Hub binds 127.0.0.1 on a random port with a random bearer token. Service stores {port, token} in memory (companion AtomicReference); Flutter plugin reads via MethodChannel `reev/runtime.endpoint` (same process) or via the bound service. Do not use Intent extras, SharedPreferences, logcat, or notification text (other apps can read intents/logs on some paths). After service restart the token changes: Flutter must re-fetch on RUNTIME_READY and reconnect with stored seq base.
- Other apps on the device can connect to loopback ports: keep token mandatory, constant-time compare, and Origin check on the WS upgrade (verify in ws.rs check_upgrade).

## Delta list
1. MANIFEST_SNIPPET.xml: permissions, service type specialUse + property. S
2. ReevRuntimeService.kt: channels, typed startForeground, Stop action, START_NOT_STICKY, endpoint handoff, onTimeout. S
3. Flutter plugin: MethodChannel endpoint getter, POST_NOTIFICATIONS prompt, start/stop from UI. S-M (app lane)
4. Hub event hook -> ReevNotifier for approval/done when app backgrounded. M
5. Idle auto-stop policy and keepalive tuning. S
6. Push relay for Doze. L
7. CA bundle build from /system/etc/security/cacerts (existing TODO). S
