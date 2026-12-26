package com.hemang.talaria

/**
 * Something registered on behalf of one owner. A recreated activity registers anew before the old
 * one is destroyed, so only the current owner may take it away.
 */
class Owned<T : Any> {
  private var owner: Any? = null
  private var value: T? = null

  /** Makes `next` the current registration, returning the one it replaces. */
  @Synchronized
  fun put(by: Any, next: T): T? = value.also {
    owner = by
    value = next
  }

  /** The registration to remove, if `by` still owns it. */
  @Synchronized
  fun take(by: Any): T? {
    if (owner !== by) return null
    return value.also {
      owner = null
      value = null
    }
  }
}
