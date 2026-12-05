// MethodChannel `reev/shortcuts`: launcher quick actions.
//
// The shortcuts are the static ones in app/src/main/res/xml/shortcuts.xml. Each
// launches MainActivity with the explicit extra `reev.action`; this plugin is
// the only reader of that extra and the only thing that talks to Dart.
//
// Contract (see app/lib/shell/shortcut_intake.dart, the Dart side):
//   takePendingAction() -> String?  the `reev.action` of the intent the activity
//       was LAUNCHED with. Consumed on read: the extra is removed, so a rebuild,
//       a config change or a second Dart call cannot replay the same launch.
//   action (native -> Dart, no reply)  the `reev.action` of a NEW intent the
//       system delivered to the live activity (warm start), so the app navigates
//       in place instead of being recreated.
//
// The extra carries an action NAME only ("new_task" | "last_session" |
// "approvals"). No session id, path, port or token ever rides in an Intent: the
// session to resume is resolved in Dart from local state.
package ai.reev.runtime

import android.content.Intent
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.embedding.engine.plugins.activity.ActivityAware
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import io.flutter.plugin.common.PluginRegistry

class ReevShortcutPlugin : FlutterPlugin, ActivityAware, MethodChannel.MethodCallHandler {
    private var ch: MethodChannel? = null
    private var binding: ActivityPluginBinding? = null

    /** Warm start: FlutterActivity.onNewIntent -> ActivityControlSurface -> here. */
    private val newIntentListener = PluginRegistry.NewIntentListener { intent ->
        val action = actionOf(intent)
        if (action == null) {
            false
        } else {
            ch?.invokeMethod("action", action)
            true
        }
    }

    override fun onAttachedToEngine(b: FlutterPlugin.FlutterPluginBinding) {
        ch = MethodChannel(b.binaryMessenger, CHANNEL).also { it.setMethodCallHandler(this) }
    }

    override fun onDetachedFromEngine(b: FlutterPlugin.FlutterPluginBinding) {
        ch?.setMethodCallHandler(null)
        ch = null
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
            else -> r.notImplemented()
        }
    }

    /** The launch action, consumed. Null when this launch was not a shortcut. */
    private fun takePendingAction(): String? {
        val intent = binding?.activity?.intent ?: return null
        val action = actionOf(intent) ?: return null
        intent.removeExtra(EXTRA_ACTION)
        return action
    }

    private fun actionOf(intent: Intent?): String? {
        val v = intent?.getStringExtra(EXTRA_ACTION)
        return if (v.isNullOrEmpty()) null else v
    }

    companion object {
        const val CHANNEL = "reev/shortcuts"

        /** Must match the <extra android:name> values in res/xml/shortcuts.xml. */
        const val EXTRA_ACTION = "reev.action"
    }
}
