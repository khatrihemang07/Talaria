package com.hemang.talaria

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class NetworkChangesTest {
  @Test
  fun onlyANewNetworkOrAddressCounts() {
    val changes = NetworkChanges()
    assertTrue(changes.seen(1, setOf("192.0.2.4/24")))
    assertFalse(changes.seen(1, setOf("192.0.2.4/24")))
    assertTrue(changes.seen(1, setOf("192.0.2.9/24")))
    assertTrue(changes.seen(2, setOf("192.0.2.9/24")))
    assertFalse(changes.lost(1))
    assertTrue(changes.lost(2))
    assertTrue(changes.seen(2, setOf("192.0.2.9/24")))
  }
}
