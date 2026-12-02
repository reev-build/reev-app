// SKELETON, not compiled or run. Replaces NodeRuntimeService.java.
package ai.reev.runtime

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.os.IBinder
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors

class ReevRuntimeService : Service() {
    private val io = Executors.newSingleThreadExecutor()

    override fun onStartCommand(i: Intent?, f: Int, id: Int): Int {
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel("reev-runtime", "Reev runtime", NotificationManager.IMPORTANCE_LOW))
        startForeground(1, Notification.Builder(this, "reev-runtime").setContentTitle("Reev").setSmallIcon(android.R.drawable.stat_notify_sync).build())
        io.execute {
            val ca = File(filesDir, "reev-ca-bundle.pem")  // TODO: build from /system/etc/security/cacerts (see NodeRuntimeSupervisor.buildSystemCaBundle)
            val cfg = JSONObject()
                .put("filesDir", filesDir.absolutePath).put("cacheDir", cacheDir.absolutePath)
                .put("nativeDir", applicationInfo.nativeLibraryDir)
                .put("workspace", File(filesDir, "workspace").absolutePath)
                .put("caBundle", if (ca.isFile) ca.absolutePath else JSONObject.NULL)
                .put("powerMode", "balanced")
            val res = JSONObject(ReevNative.start(cfg.toString()))
            // TODO: hand {port, token} to Flutter via MethodChannel; node-assets extraction must run before start()
            if (!res.optBoolean("ok")) stopSelf()
        }
        return START_STICKY
    }

    override fun onDestroy() { ReevNative.stop(); io.shutdownNow(); super.onDestroy() }
    override fun onBind(i: Intent?): IBinder? = null
}
