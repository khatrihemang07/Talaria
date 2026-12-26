package com.hemang.talaria

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.android.gms.common.moduleinstall.ModuleInstall
import com.google.android.gms.common.moduleinstall.ModuleInstallRequest
import com.google.mlkit.common.MlKitException
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScanner
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import java.io.File

/** What Rust asks of Android: the phone's name, the saved copy's key, the QR scanner and links. */
@TauriPlugin
class LinkPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun deviceName(invoke: Invoke) {
    val resolver = activity.contentResolver
    val chosen = Settings.Global.getString(resolver, Settings.Global.DEVICE_NAME)
    // Readable without a permission only on some phones; others refuse, and that is fine.
    val bluetooth = runCatching { Settings.Secure.getString(resolver, "bluetooth_name") }.getOrNull()
    val name = DeviceName.of(chosen, bluetooth, Build.MANUFACTURER, Build.MODEL)
    invoke.resolve(JSObject().put("name", name))
  }

  /** Opens a link Rust has checked: a web page or a mail address. */
  @Command
  fun openLink(invoke: Invoke) {
    val link = Uri.parse(invoke.getArgs().getString("url"))
    try {
      activity.startActivity(Intent(Intent.ACTION_VIEW, link).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
      invoke.resolve()
    } catch (e: ActivityNotFoundException) {
      invoke.reject("No app on this phone can open that link.")
    }
  }

  /** One line in logcat, which Rust cannot write to itself. Only the Sandbox asks. */
  @Command
  fun warn(invoke: Invoke) {
    Log.w("Talaria", invoke.getArgs().getString("message"))
    invoke.resolve()
  }

  @Command
  fun dataKey(invoke: Invoke) {
    try {
      val key = DataKey(File(activity.filesDir, "link-data.key"), KeystoreWrapper()).load()
      val bytes = JSArray()
      for (byte in key) bytes.put(byte.toInt() and 0xff)
      invoke.resolve(JSObject().put("key", bytes))
    } catch (e: Exception) {
      invoke.reject("The phone's key store could not be used.")
    }
  }

  /** Answers when the scanner closes: with the pairing link, or a sentence saying why not. */
  @Command
  fun scan(invoke: Invoke) {
    val services = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(activity)
    if (services != ConnectionResult.SUCCESS) {
      invoke.reject(Scan.NO_PLAY_SERVICES)
      return
    }
    activity.runOnUiThread {
      val options = GmsBarcodeScannerOptions.Builder()
        .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
        .build()
      val scanner = GmsBarcodeScanning.getClient(activity, options)
      scanner.startScan()
        .addOnSuccessListener { barcode ->
          val link = Scan.link(barcode.rawValue)
          if (link == null) invoke.reject(Scan.NOT_TALARIA)
          else invoke.resolve(JSObject().put("link", link))
        }
        .addOnCanceledListener { invoke.reject(Scan.CANCELLED) }
        .addOnFailureListener { error ->
          val sentence = Scan.failure((error as? MlKitException)?.errorCode ?: -1)
          if (sentence == Scan.NOT_DOWNLOADED) download(scanner)
          invoke.reject(sentence)
        }
    }
  }

  // Asks Play services for the scanner now, rather than whenever it gets round to it.
  private fun download(scanner: GmsBarcodeScanner) {
    ModuleInstall.getClient(activity)
      .installModules(ModuleInstallRequest.newBuilder().addApi(scanner).build())
  }
}
