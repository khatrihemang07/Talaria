package com.hemang.talaria

import android.content.Intent

/**
 * Sandbox only, for testing pairing without a camera:
 * `adb shell am start -n com.hemang.talaria.sandbox/com.hemang.talaria.MainActivity --es talaria_pair '<link>'`.
 * The production app is built with an empty object of the same name (src/production).
 */
object SandboxPairing {
  private const val EXTRA = "talaria_pair"

  @JvmStatic private external fun nativeSandboxPair(link: String)

  fun take(intent: Intent?) {
    val link = Scan.link(intent?.getStringExtra(EXTRA)) ?: return
    // Once: a recreated activity gets the same intent again.
    intent?.removeExtra(EXTRA)
    nativeSandboxPair(link)
  }
}
