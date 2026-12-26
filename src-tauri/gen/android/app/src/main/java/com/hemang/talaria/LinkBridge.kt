package com.hemang.talaria

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network

/**
 * The Kotlin end of the companion link's lifecycle: tells the Rust library when Talaria is in front
 * and when the phone's network changes. Every call is safe without the library: it does nothing.
 */
object LinkBridge {
  private val loaded: Boolean by lazy {
    try {
      System.loadLibrary("talaria_lib")
      true
    } catch (e: UnsatisfiedLinkError) {
      false
    }
  }

  @JvmStatic private external fun nativeForeground(front: Boolean)

  @JvmStatic private external fun nativeNetworkChanged()

  private var manager: ConnectivityManager? = null
  private var callback: ConnectivityManager.NetworkCallback? = null
  private val networks = NetworkChanges()

  fun foreground(front: Boolean) {
    if (loaded) nativeForeground(front)
  }

  private fun report(changed: Boolean) {
    if (changed && loaded) nativeNetworkChanged()
  }

  /**
   * Watches the network the phone is using, VPNs such as Tailscale included, since the Mac may be
   * reachable only through one. Calling it again replaces the earlier registration.
   */
  @Synchronized
  fun watch(context: Context) {
    unwatch()
    val connectivity = context.applicationContext
      .getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
    val watcher = object : ConnectivityManager.NetworkCallback() {
      override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) {
        val addresses = properties.linkAddresses.map { it.toString() }.toSet()
        report(networks.seen(network.networkHandle, addresses))
      }

      override fun onLost(network: Network) {
        report(networks.lost(network.networkHandle))
      }
    }
    try {
      connectivity.registerDefaultNetworkCallback(watcher)
    } catch (e: RuntimeException) {
      // Without it the link still retries by itself.
      return
    }
    manager = connectivity
    callback = watcher
  }

  @Synchronized
  fun unwatch() {
    val watcher = callback ?: return
    try {
      manager?.unregisterNetworkCallback(watcher)
    } catch (e: IllegalArgumentException) {
      // Already gone.
    }
    callback = null
    manager = null
    networks.clear()
  }
}
