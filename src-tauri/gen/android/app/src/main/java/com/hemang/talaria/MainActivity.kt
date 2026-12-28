package com.hemang.talaria

import android.app.UiModeManager
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.os.Bundle
import android.view.HapticFeedbackConstants
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import java.io.File

class MainActivity : TauriActivity() {
  private var page: WebView? = null
  // The system's text size that the page's zoom was taken from.
  private var fontScale = 1f

  // Made with the activity: the save screen has to be asked for before it starts.
  private val files = FileSaver(this)

  // Safe-area insets in CSS pixels, read by the page (src/android_bridge.js).
  @Volatile private var insets = """{"top":0,"bottom":0,"left":0,"right":0}"""

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    val theme = savedTheme()
    followForSplash(theme)
    super.onCreate(savedInstanceState)
    window.setBackgroundDrawable(ColorDrawable(pageColour(isDark(theme))))
    styleBars(isDark(theme))
    LinkBridge.watch(this)
    SandboxPairing.take(intent)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    SandboxPairing.take(intent)
  }

  override fun onStart() {
    super.onStart()
    LinkBridge.foreground(true)
  }

  override fun onDestroy() {
    LinkBridge.unwatch(this)
    super.onDestroy()
  }

  override fun onStop() {
    LinkBridge.foreground(false)
    followForSplash(savedTheme())
    super.onStop()
  }

  // The engine's settings file, read directly: the colours are needed before anything else runs.
  private fun savedTheme(): String = runCatching {
    val core = File(dataDir, "settings.toml").readText()
      .substringAfter("[core]", "").substringBefore("\n[")
    Regex("(?m)^theme *= *\"(\\w+)\"").find(core)?.groupValues?.get(1)
  }.getOrNull() ?: "system"

  private fun isDark(theme: String): Boolean {
    val night = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
    return theme == "dark" || (theme == "system" && night == Configuration.UI_MODE_NIGHT_YES)
  }

  // Android draws the splash before the app runs; from 12 it remembers a night mode for it.
  private fun followForSplash(theme: String) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
    getSystemService(UiModeManager::class.java).setApplicationNightMode(
      when (theme) {
        "dark" -> UiModeManager.MODE_NIGHT_YES
        "light" -> UiModeManager.MODE_NIGHT_NO
        // Follows the system.
        else -> UiModeManager.MODE_NIGHT_AUTO
      }
    )
  }

  private fun pageColour(dark: Boolean) = Color.parseColor(if (dark) "#1b1b19" else "#fdfdfb")

  private fun styleBars(dark: Boolean) {
    val controller = WindowCompat.getInsetsController(window, window.decorView)
    // "Light" bars have dark icons.
    controller.isAppearanceLightStatusBars = !dark
    controller.isAppearanceLightNavigationBars = !dark
  }

  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    // Another display size has other bars, in other CSS pixels.
    ViewCompat.requestApplyInsets(findViewById(android.R.id.content))
    if (newConfig.fontScale != fontScale) followTextSize(newConfig.fontScale)
  }

  // A WebView takes the system's text size only when it is made, and this one outlives a change.
  private fun followTextSize(scale: Float) {
    val shown = page ?: return
    fontScale = scale
    // Asked of a new one, so that it is exactly what a start would give.
    val fresh = WebView(this)
    shown.settings.textZoom = fresh.settings.textZoom
    fresh.destroy()
    // The window keeps its size, so the page is told to measure its text again, a moment later
    // for the zoom to have reached it.
    shown.postDelayed(
      { shown.evaluateJavascript("window.dispatchEvent(new Event('resize'))", null) },
      300
    )
  }

  override fun onWebViewCreate(webView: WebView) {
    page = webView
    fontScale = resources.configuration.fontScale
    // The WebView is white until the page paints.
    webView.setBackgroundColor(pageColour(isDark(savedTheme())))
    webView.addJavascriptInterface(Bridge(), "TalariaAndroid")
    followInsets(webView)
    // Posted, so it is added after Tauri's own callbacks and is asked first.
    webView.post { handleBack(webView) }
  }

  // Edge to edge: the page draws under the system bars and cutouts and pads itself from the
  // insets; only the keyboard shrinks the page.
  private fun followInsets(webView: WebView) {
    val content = findViewById<android.view.View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, all ->
      val bars = all.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
      )
      val keyboard = all.getInsets(WindowInsetsCompat.Type.ime()).bottom
      view.setPadding(0, 0, 0, keyboard)
      val density = resources.displayMetrics.density
      val bottom = if (keyboard > 0) 0 else bars.bottom
      insets = """{"top":${bars.top / density},"bottom":${bottom / density},"left":${bars.left / density},"right":${bars.right / density}}"""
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

    // Felt only if the phone's own touch feedback is on, and needs no permission.
    @JavascriptInterface
    fun haptic(kind: String) {
      val effect = when {
        kind == "done" && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R -> HapticFeedbackConstants.CONFIRM
        kind == "done" -> HapticFeedbackConstants.VIRTUAL_KEY
        else -> HapticFeedbackConstants.CLOCK_TICK
      }
      runOnUiThread { window.decorView.performHapticFeedback(effect) }
    }

    // A file from the engine, written a part at a time; see FileSaver.
    @JavascriptInterface
    fun saveStart(name: String, mime: String): String = files.start(name, mime)

    @JavascriptInterface
    fun saveState(handle: String): String = files.state(handle)

    @JavascriptInterface
    fun saveChunk(handle: String, base64: String): Boolean = files.write(handle, base64)

    @JavascriptInterface
    fun saveEnd(handle: String): String = files.end(handle)

    @JavascriptInterface
    fun saveCancel(handle: String) = files.cancel(handle)

    // Called from a WebView thread; window changes need the UI thread.
    @JavascriptInterface
    fun setTheme(theme: String) {
      val dark = theme == "dark"
      runOnUiThread {
        styleBars(dark)
        // Shows behind the keyboard.
        window.decorView.setBackgroundColor(pageColour(dark))
        // Remembered for the next splash now, in case the app is killed without stopping. The pause
        // lets the engine finish saving the choice.
        window.decorView.postDelayed({ followForSplash(savedTheme()) }, 500)
      }
    }
  }
}
