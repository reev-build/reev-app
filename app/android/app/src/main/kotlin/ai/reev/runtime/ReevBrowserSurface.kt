package ai.reev.runtime

import android.content.Context
import android.view.View
import android.view.ViewGroup
import io.flutter.plugin.common.StandardMessageCodec
import io.flutter.plugin.platform.PlatformView
import io.flutter.plugin.platform.PlatformViewFactory

/**
 * The side pane's surface for the agent's own WebView.
 *
 * The host has always created one WebView per workspace and drawn it offscreen; the pane used to
 * run a second browser of its own, which is why the page the agent drove was never the page the
 * user saw. This attaches the host's WebView to Flutter instead, so there is one browser.
 *
 * Lifecycle is split deliberately: the host creates and destroys (its `close` command is the only
 * place a WebView dies), and this class only attaches and detaches. Detaching on dispose is what
 * lets the pane close or the activity rotate without killing the agent's page.
 */
class ReevBrowserSurface(
    private val host: ReevBrowserHost,
    private val workspaceKey: String,
) : PlatformView {
    private val web: android.webkit.WebView = host.surface(workspaceKey)

    override fun getView(): View {
        // A View has exactly one parent. Handing it to the platform-view wrapper while it is still
        // in a previous wrapper would throw, and that is the case a rebuilt pane hits.
        (web.parent as? ViewGroup)?.removeView(web)
        return web
    }

    override fun dispose() {
        // Detach, never destroy: the WebView belongs to the host and outlives this surface.
        (web.parent as? ViewGroup)?.removeView(web)
    }
}

/** Creation params: `{workspaceKey: String}` - the workspace whose WebView to show. */
class ReevBrowserSurfaceFactory(
    private val host: () -> ReevBrowserHost?,
) : PlatformViewFactory(StandardMessageCodec.INSTANCE) {
    override fun create(context: Context?, viewId: Int, args: Any?): PlatformView {
        val h = host()
        val key = (args as? Map<*, *>)?.get("workspaceKey") as? String
        if (h == null) {
            // No host yet (the engine is still starting). A placeholder keeps the pane alive
            // instead of throwing on the platform thread, and the pane's poll replaces it.
            return if (context != null) Placeholder(context)
            else throw IllegalStateException("no browser host and no context")
        }
        return ReevBrowserSurface(h, key ?: h.surfaceKey())
    }

    private class Placeholder(context: Context) : PlatformView {
        private val view = android.widget.FrameLayout(context)
        override fun getView(): View = view
        override fun dispose() {}
    }
}
