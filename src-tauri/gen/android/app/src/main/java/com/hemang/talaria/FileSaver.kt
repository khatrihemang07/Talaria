package com.hemang.talaria

import android.app.Activity
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.util.Base64
import androidx.activity.ComponentActivity
import androidx.activity.result.contract.ActivityResultContracts
import java.io.OutputStream
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

/**
 * Writes a file the page receives in parts, so it is never held whole. From Android 10 it goes into
 * Documents/Talaria through MediaStore; on 8 and 9 the system's save screen says where. Neither
 * needs a permission. Nothing saved is opened.
 *
 * The page calls from a WebView thread: `start`, then `state` until it is not `waiting`, then
 * `write` for each part and `end`, or `cancel`.
 */
class FileSaver(private val activity: ComponentActivity) {
  private class Saving(@Volatile var state: String) {
    @Volatile var target: Uri? = null
    var out: OutputStream? = null
  }

  private val held = ConcurrentHashMap<String, Saving>()

  /** The save the screen now open is for. */
  @Volatile private var choosing: String? = null

  private val chooser =
    activity.registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
      val saving = choosing?.let(held::get)
      choosing = null
      val target = result.data?.data?.takeIf { result.resultCode == Activity.RESULT_OK }
      saving?.target = target
      saving?.state = if (target == null) "cancelled" else "ready"
    }

  private val inMediaStore = Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q

  fun start(name: String, mime: String): String {
    val handle = UUID.randomUUID().toString()
    val type = mime.ifBlank { "application/octet-stream" }
    val clean = name.replace(Regex("[\\p{Cntrl}/\\\\:*?\"<>|]"), "_").trimStart('.').ifBlank { "file" }
    if (inMediaStore) {
      val saving = Saving("failed")
      runCatching {
        val values = ContentValues().apply {
          put(MediaStore.MediaColumns.DISPLAY_NAME, clean)
          put(MediaStore.MediaColumns.MIME_TYPE, type)
          put(MediaStore.MediaColumns.RELATIVE_PATH, "Documents/Talaria")
          // Hidden from other apps until it is whole.
          put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        val files = MediaStore.Files.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        saving.target = activity.contentResolver.insert(files, values)
        if (saving.target != null) saving.state = "ready"
      }
      held[handle] = saving
    } else {
      held[handle] = Saving("waiting")
      choosing = handle
      val ask = Intent(Intent.ACTION_CREATE_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE)
        .setType(type)
        .putExtra(Intent.EXTRA_TITLE, clean)
      activity.runOnUiThread {
        runCatching { chooser.launch(ask) }.onFailure { held[handle]?.state = "failed" }
      }
    }
    return handle
  }

  fun state(handle: String): String = held[handle]?.state ?: "failed"

  fun write(handle: String, base64: String): Boolean {
    val saving = held[handle] ?: return false
    val target = saving.target ?: return false
    return runCatching {
      val out = saving.out
        ?: activity.contentResolver.openOutputStream(target)!!.also { saving.out = it }
      out.write(Base64.decode(base64, Base64.DEFAULT))
    }.isSuccess
  }

  /** Where the file is, in words for the user; empty if it could not be finished. */
  fun end(handle: String): String {
    val saving = held[handle] ?: return ""
    val target = saving.target ?: return ""
    val said = runCatching {
      // An empty file has had no part.
      (saving.out ?: activity.contentResolver.openOutputStream(target)!!).close()
      if (!inMediaStore) return@runCatching "Saved ${nameOf(target)}."
      val done = ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }
      activity.contentResolver.update(target, done, null, null)
      "Saved to Documents/Talaria as ${nameOf(target)}."
    }.getOrDefault("")
    if (said.isEmpty()) cancel(handle) else held.remove(handle)
    return said
  }

  /** Stops, and takes away what was written. */
  fun cancel(handle: String) {
    val saving = held.remove(handle) ?: return
    if (choosing == handle) choosing = null
    runCatching { saving.out?.close() }
    val target = saving.target ?: return
    runCatching {
      if (inMediaStore) activity.contentResolver.delete(target, null, null)
      else DocumentsContract.deleteDocument(activity.contentResolver, target)
    }
  }

  /** The name the system gave it, which has a number added when the name was taken. */
  private fun nameOf(target: Uri): String =
    activity.contentResolver
      .query(target, arrayOf(MediaStore.MediaColumns.DISPLAY_NAME), null, null, null)
      ?.use { if (it.moveToFirst()) it.getString(0) else null }
      ?: "the file"
}
