package com.hemang.talaria

import android.graphics.Color
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  // Safe-area insets in CSS pixels, read by the page (src/android_bridge.js).
  @Volatile private var insets = """{"top":0,"bottom":0}"""

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) {
    webView.addJavascriptInterface(Bridge(), "TalariaAndroid")
    followInsets(webView)
    // Posted, so it is added after Tauri's own callbacks and is asked first.
    webView.post { handleBack(webView) }
  }

  // Edge to edge: the page draws under the system bars and pads itself from the insets; the
  // keyboard and side cutouts shrink the page.
  private fun followInsets(webView: WebView) {
    val content = findViewById<android.view.View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, all ->
      val bars = all.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
      )
      val keyboard = all.getInsets(WindowInsetsCompat.Type.ime()).bottom
      view.setPadding(bars.left, 0, bars.right, keyboard)
      val density = resources.displayMetrics.density
      val bottom = if (keyboard > 0) 0 else bars.bottom
      insets = """{"top":${bars.top / density},"bottom":${bottom / density}}"""
      webView.evaluateJavascript("window.__talariaInsets && window.__talariaInsets()", null)
      // Consumed, so the WebView does not count them a second time.
      WindowInsetsCompat.CONSUMED
    }
    ViewCompat.requestApplyInsets(content)
  }

  // The interface closes whatever is open; with nothing left, Back leaves the app running behind.
  private fun handleBack(webView: WebView) {
    onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        webView.evaluateJavascript("Boolean(window.talaria && window.talaria.handleBack())") {
          if (it != "true") moveTaskToBack(true)
        }
      }
    })
  }

  private inner class Bridge {
    @JavascriptInterface
    fun insets(): String = this@MainActivity.insets

    // Called from a WebView thread; window changes need the UI thread.
    @JavascriptInterface
    fun setTheme(theme: String) {
      val dark = theme == "dark"
      runOnUiThread {
        val controller = WindowCompat.getInsetsController(window, window.decorView)
        // "Light" bars have dark icons.
        controller.isAppearanceLightStatusBars = !dark
        controller.isAppearanceLightNavigationBars = !dark
        // Shows beside cutouts and behind the keyboard.
        window.decorView.setBackgroundColor(Color.parseColor(if (dark) "#1b1b19" else "#fdfdfb"))
      }
    }
  }
}
