// Minimal Android host for seed-native: the hero sky's .wasm, interpreted by
// wasmi and painted by tiny-skia inside Rust, copied into a Bitmap each frame.
package boo.arcana.seednative.demo

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.Color
import android.os.Bundle
import android.util.Log
import android.view.Choreographer
import android.view.Gravity
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import java.nio.ByteBuffer
import uniffi.seed_native.SeedCanvas

class MainActivity : Activity(), Choreographer.FrameCallback {
    private lateinit var image: ImageView
    private lateinit var label: TextView
    private var canvas: SeedCanvas? = null
    private var bitmap: Bitmap? = null
    private val t0 = System.nanoTime()
    private val times = ArrayList<Double>()
    private var header = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val dark = intent.getStringExtra("theme") == "dark"
        val root = FrameLayout(this)
        root.setBackgroundColor(if (dark) Color.rgb(0x0b, 0x11, 0x1a) else Color.rgb(0xec, 0xef, 0xf3))
        image = ImageView(this).apply { scaleType = ImageView.ScaleType.FIT_XY }
        label = TextView(this).apply {
            setTextColor(if (dark) Color.WHITE else Color.BLACK); textSize = 11f; setPadding(24, 120, 24, 0)
        }
        root.addView(image, FrameLayout.LayoutParams(-1, -1))
        root.addView(label, FrameLayout.LayoutParams(-1, -2, Gravity.TOP))
        setContentView(root)
        root.post {
            val name = if (dark) "homepage-dark" else "homepage-light"
            val wasm = assets.open("$name.wasm").readBytes()
            val scale = minOf(resources.displayMetrics.density, 2f)
            try {
                canvas = SeedCanvas(wasm, (root.width / scale).toInt().toUInt(), (root.height / scale).toInt().toUInt(), scale)
                header = "seed-native · $name.wasm (${wasm.size} B)\nwasmi + tiny-skia via UniFFI"
                label.text = header
                Choreographer.getInstance().postFrameCallback(this)
            } catch (e: Exception) {
                label.text = "load failed: $e"
            }
        }
    }

    override fun doFrame(frameTimeNanos: Long) {
        val c = canvas ?: return
        val s = System.nanoTime()
        try {
            val f = c.render(5.0 + (s - t0) / 1e9, 0.5)
            val w = f.width.toInt(); val h = f.height.toInt()
            val bm = bitmap?.takeIf { it.width == w && it.height == h }
                ?: Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { bitmap = it }
            bm.copyPixelsFromBuffer(ByteBuffer.wrap(f.rgba)) // premultiplied RGBA = ARGB_8888 memory layout
            image.setImageBitmap(bm); image.invalidate()
        } catch (e: Exception) {
            label.text = "frame failed: $e"; return
        }
        times.add((System.nanoTime() - s) / 1e6)
        if (times.size == 120) {
            times.sort()
            val msg = String.format("frame (render+blit) median %.2f ms · p95 %.2f ms", times[60], times[113])
            Log.i("SEEDNATIVE", msg)
            label.text = "$header\n$msg"
            times.clear()
        }
        Choreographer.getInstance().postFrameCallback(this)
    }
}
