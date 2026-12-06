// MethodChannel `reev/pdf`: PDF page rendering through the platform's own android.graphics.pdf.PdfRenderer.
//   open(path)           -> Int page count. Replaces any document already open.
//   render(index, width) -> PNG bytes of page `index` (0-based) rendered `width` pixels wide.
//   close()              -> releases the renderer and its file descriptor.
// Why the platform renderer and not pdfrx: pdfrx bundles libpdfium (about 6.3 MB per ABI) plus a native-assets
// build that needs clang, and this app ships Android only, where PdfRenderer is already present. The viewer the
// reference shows needs previous/next, a page number and zoom, and none of that needs a text layer.
// Threading: PdfRenderer is not thread safe and a page render is far too slow for the platform thread, so every
// call runs on one serial executor and its result is delivered back on the main thread. `open` and `close` share
// that queue, which is what keeps a render from racing the document it renders.
// Failure is a result error, never a crash: a missing file, a document the platform refuses and an index out of
// range all come back as `pdf_error`, which the Dart side shows as the preview's own unavailable line.
package ai.reev.runtime

import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.concurrent.Executors

class ReevPdfPlugin : FlutterPlugin, MethodChannel.MethodCallHandler {
    private lateinit var ch: MethodChannel
    private val main = Handler(Looper.getMainLooper())
    private val io = Executors.newSingleThreadExecutor()

    // Document state. Touched only from `io`.
    private var fd: ParcelFileDescriptor? = null
    private var renderer: PdfRenderer? = null

    override fun onAttachedToEngine(b: FlutterPlugin.FlutterPluginBinding) {
        ch = MethodChannel(b.binaryMessenger, "reev/pdf"); ch.setMethodCallHandler(this)
    }

    override fun onDetachedFromEngine(b: FlutterPlugin.FlutterPluginBinding) {
        ch.setMethodCallHandler(null)
        // The engine is going away: let go of the descriptor even if Dart never called close().
        try { io.execute { closeDoc() } } catch (_: Throwable) {}
        io.shutdown()
    }

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "open" -> {
                val path = call.argument<String>("path")
                if (path == null) { result.error("pdf_error", "path is required", null); return }
                io.execute {
                    try {
                        closeDoc()
                        val p = ParcelFileDescriptor.open(File(path), ParcelFileDescriptor.MODE_READ_ONLY)
                        val r = try {
                            PdfRenderer(p)
                        } catch (e: Throwable) {
                            p.close()
                            throw e
                        }
                        fd = p; renderer = r
                        ok(result, r.pageCount)
                    } catch (e: Throwable) { fail(result, e) }
                }
            }
            "render" -> {
                val index = call.argument<Int>("index")
                val width = call.argument<Int>("width")
                if (index == null || width == null) { result.error("pdf_error", "index and width are required", null); return }
                io.execute {
                    try { ok(result, renderPage(index, width)) } catch (e: Throwable) { fail(result, e) }
                }
            }
            "close" -> io.execute { closeDoc(); ok(result, null) }
            else -> result.notImplemented()
        }
    }

    /** Page `index` at `widthPx` wide, as PNG bytes. Aspect ratio comes from the page itself. */
    private fun renderPage(index: Int, widthPx: Int): ByteArray {
        val r = renderer ?: throw IllegalStateException("no document open")
        if (index < 0 || index >= r.pageCount) throw IndexOutOfBoundsException("page $index of ${r.pageCount}")
        r.openPage(index).use { page ->
            val w = if (widthPx > 0) widthPx else page.width
            val h = maxOf(1, (w.toLong() * page.height / maxOf(1, page.width)).toInt())
            val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            try {
                // PdfRenderer paints nothing where the page is blank, and a transparent bitmap reads as black
                // once it is a PNG. A page is paper: fill white before rendering onto it.
                bmp.eraseColor(Color.WHITE)
                page.render(bmp, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                val out = ByteArrayOutputStream()
                bmp.compress(Bitmap.CompressFormat.PNG, 100, out)
                return out.toByteArray()
            } finally {
                bmp.recycle()
            }
        }
    }

    /** Closes the renderer before the descriptor: PdfRenderer requires it. Idempotent. */
    private fun closeDoc() {
        val r = renderer
        renderer = null
        try { r?.close() } catch (_: Throwable) {}
        val p = fd
        fd = null
        try { p?.close() } catch (_: Throwable) {}
    }

    private fun ok(r: MethodChannel.Result, v: Any?) = main.post { r.success(v) }
    private fun fail(r: MethodChannel.Result, e: Throwable) =
        main.post { r.error("pdf_error", e.message ?: e.javaClass.simpleName, null) }
}
