package com.hemang.talaria

/** Tells a real change of network from Android repeating what it already said. */
class NetworkChanges {
  private var current: Pair<Long, Set<String>>? = null

  @Synchronized
  fun seen(network: Long, addresses: Set<String>): Boolean {
    val next = network to addresses
    if (next == current) return false
    current = next
    return true
  }

  @Synchronized
  fun lost(network: Long): Boolean {
    if (current?.first != network) return false
    current = null
    return true
  }

  @Synchronized
  fun clear() {
    current = null
  }
}
