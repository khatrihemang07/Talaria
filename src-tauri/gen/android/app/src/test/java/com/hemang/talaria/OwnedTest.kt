package com.hemang.talaria

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class OwnedTest {
  @Test
  fun theOldOwnerCannotRemoveWhatTheNewOneRegistered() {
    val watcher = Owned<String>()
    val old = Any()
    val new = Any()
    assertNull(watcher.put(old, "first"))
    assertEquals("first", watcher.put(new, "second"))
    assertNull(watcher.take(old))
    assertEquals("second", watcher.take(new))
    assertNull(watcher.take(new))
  }
}
