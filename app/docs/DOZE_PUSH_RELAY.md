# Doze push relay: design (not built)

Problem: while the app is dead or the FGS is idle-stopped, an approval or a finished run cannot reach the phone. A foreground service holds Doze off only while it runs (android/runtime-delta/NOTES.md); high-priority FCM is the only supported wake from Doze when it is not running.

Already in place: hub `HubConfig.notifier` emits {kind: approvalNeeded|runCompleted, sessionId, interactionId?, phase?} -> JNI -> ReevNotifyListener -> generic notification. That covers a RUNNING service (including backgrounded + Doze-exempt FGS). After an idle stop there is nothing running, so by the idle-stop rule nothing is pending either (stop only happens with no running session and no pending interaction). So the relay is only needed for: (a) OEM task-killer killed the service while a run was active, (b) the hub being remote (desktop relay host) rather than the embedded one.

Design:
1. Token: Dart asks Kotlin for an FCM registration token (new plugin method `pushToken`) or a UnifiedPush endpoint; stored via the vault-free kv, sent to the hub with `host/notifications/registerPush {kind: fcm|unifiedpush, token}`.
2. Hub side: notifier callback, in addition to the JNI listener, POSTs {token, kind, sessionId} (NO titles, no command text) to a relay endpoint. Payload is a high-priority data message; the app's FirebaseMessagingService (Kotlin) posts the same generic notification via ReevNotifier and restarts the FGS only on user tap.
3. Relay server: a tiny stateless forwarder holding the FCM server credential. It must not store content. UnifiedPush avoids Google entirely and needs no credential.

Blocked on decisions (not code):
- FCM vs UnifiedPush vs both (FCM needs a Firebase project + google-services.json in the APK; not available here).
- Who hosts the relay and holds the service credential.
- Whether the embedded hub (local-only) should ever call out to the network.
Recommendation: skip the relay for the embedded hub (the FGS covers it); build it only if the remote-hub mode ships. Nothing in the app depends on it.
