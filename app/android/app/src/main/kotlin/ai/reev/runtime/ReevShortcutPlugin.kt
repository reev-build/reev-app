// MethodChannel `reev/shortcuts`: launcher quick actions.
//
// Two kinds of entry point share this channel:
//   1. STATIC shortcuts (res/xml/shortcuts.xml). The activity is launched with
//      the explicit extra `reev.action`.
//   2. DYNAMIC shortcuts for the user's recent tasks, pushed by Dart through
//      `setRecentTasks` with ShortcutManagerCompat. Each one carries
//      `reev.action=open_session` and `reev.session=<id>`.
//
// Contract (Dart side: app/lib/shell/shortcut_intake.dart):
//   takePendingAction() -> {action, session?} | null
//       The extra set of the intent the activity was LAUNCHED with. Consumed on
//       read (the extras are removed), so a rebuild, a config change or a
//       second Dart call cannot replay the same launch.
//   action (native -> Dart, no reply)
//       {action, session?} of a NEW intent the system delivered to the live
//       activity (warm start), so the app navigates in place.
//   setRecentTasks({tasks: [{id, title}, ...]})
//       Replaces the dynamic shortcuts. Returns how many were set, or -1 when
//       the platform refused (rate limit) or no activity is attached.
//
// No token, port, path or file ever rides in an Intent. A session id does, for
// a dynamic shortcut, because that shortcut IS that task; the Dart side only
// ever routes it to /session/<id>.
package ai.reev.runtime

import android.content.Context
import android.content.Intent
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import dev.reev.reev_app.R
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.embedding.engine.plugins.activity.ActivityAware
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import io.flutter.plugin.common.PluginRegistry

class ReevShortcutPlugin : FlutterPlugin, ActivityAware, MethodChannel.MethodCallHandler {
    private var ch: MethodChannel? = null
    private var binding: ActivityPluginBinding? = null
    private var appCtx: Context? = null

    /** Warm start: FlutterActivity.onNewIntent -> ActivityControlSurface -> here. */
    private val newIntentListener = PluginRegistry.NewIntentListener { intent ->
        val action = actionOf(intent)
        if (action == null) {
            false
        } else {
            ch?.invokeMethod("action", payload(intent, action))
            true
        }
    }

    override fun onAttachedToEngine(b: FlutterPlugin.FlutterPluginBinding) {
        appCtx = b.applicationContext
        ch = MethodChannel(b.binaryMessenger, CHANNEL).also { it.setMethodCallHandler(this) }
    }

    override fun onDetachedFromEngine(b: FlutterPlugin.FlutterPluginBinding) {
        ch?.setMethodCallHandler(null)
        ch = null
        appCtx = null
    }

    override fun onAttachedToActivity(b: ActivityPluginBinding) {
        binding = b
        b.addOnNewIntentListener(newIntentListener)
    }

    override fun onDetachedFromActivity() {
        binding?.removeOnNewIntentListener(newIntentListener)
        binding = null
    }

    override fun onReattachedToActivityForConfigChanges(b: ActivityPluginBinding) = onAttachedToActivity(b)

    override fun onDetachedFromActivityForConfigChanges() = onDetachedFromActivity()

    override fun onMethodCall(call: MethodCall, r: MethodChannel.Result) {
        when (call.method) {
            "takePendingAction" -> r.success(takePendingAction())
            "setRecentTasks" -> r.success(setRecentTasks(call.argument<List<*>>("tasks") ?: emptyList<Any?>()))
            else -> r.notImplemented()
        }
    }

    /** The launch request, consumed. Null when this launch was not a shortcut. */
    private fun takePendingAction(): Map<String, Any?>? {
        val intent = binding?.activity?.intent ?: return null
        val action = actionOf(intent) ?: return null
        val out = payload(intent, action)
        intent.removeExtra(EXTRA_ACTION)
        intent.removeExtra(EXTRA_SESSION)
        return out
    }

    private fun payload(intent: Intent, action: String): Map<String, Any?> =
        mapOf("action" to action, "session" to intent.getStringExtra(EXTRA_SESSION))

    private fun actionOf(intent: Intent?): String? {
        val v = intent?.getStringExtra(EXTRA_ACTION)
        return if (v.isNullOrEmpty()) null else v
    }

    /**
     * Replaces the dynamic shortcuts with [raw] ({id, title} maps, most recent
     * first). The launch intent of the app is the template, so the shortcuts
     * survive an activity rename: only the extras differ.
     */
    private fun setRecentTasks(raw: List<*>): Int {
        val ctx = binding?.activity?.applicationContext ?: appCtx ?: return -1
        val template = ctx.packageManager.getLaunchIntentForPackage(ctx.packageName) ?: return -1
        val items = ArrayList<ShortcutInfoCompat>(raw.size)
        for ((i, e) in raw.withIndex()) {
            val m = e as? Map<*, *> ?: continue
            val id = (m["id"] as? String)?.trim().orEmpty()
            if (id.isEmpty()) continue
            val title = (m["title"] as? String)?.trim().orEmpty().ifEmpty { FALLBACK_TITLE }
            val intent = Intent(template)
                .putExtra(EXTRA_ACTION, ACTION_OPEN_SESSION)
                .putExtra(EXTRA_SESSION, id)
            items.add(
                ShortcutInfoCompat.Builder(ctx, SHORTCUT_ID_PREFIX + id)
                    .setShortLabel(title.take(SHORT_LABEL_MAX))
                    .setLongLabel(title.take(LONG_LABEL_MAX))
                    .setIcon(IconCompat.createWithResource(ctx, R.drawable.ic_shortcut_last_task))
                    .setIntent(intent)
                    .setRank(i)
                    .build()
            )
        }
        return try {
            if (ShortcutManagerCompat.setDynamicShortcuts(ctx, items)) items.size else -1
        } catch (t: Throwable) {
            // Rate limited or a launcher that refuses the set: keep the old one.
            -1
        }
    }

    companion object {
        const val CHANNEL = "reev/shortcuts"

        /** Must match the <extra android:name> values in res/xml/shortcuts.xml. */
        const val EXTRA_ACTION = "reev.action"
        const val EXTRA_SESSION = "reev.session"

        /** Action value for a dynamic shortcut (see ShortcutAction.openSession). */
        const val ACTION_OPEN_SESSION = "open_session"

        private const val SHORTCUT_ID_PREFIX = "reev.task."
        private const val FALLBACK_TITLE = "Task"
        private const val SHORT_LABEL_MAX = 12
        private const val LONG_LABEL_MAX = 40
    }
}
