package com.hemang.talaria

import java.io.File
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class DataKeyTest {
  @get:Rule val folder = TemporaryFolder()

  /** Stands in for the Keystore: flips every bit, and can lose its key. */
  private class Flip : Wrapper {
    var lost = false

    override fun wrap(plain: ByteArray) = ByteArray(plain.size) { (plain[it].toInt() xor 0xff).toByte() }

    override fun unwrap(wrapped: ByteArray): ByteArray {
      check(!lost) { "The key is gone." }
      return wrap(wrapped)
    }

    override fun reset() {
      lost = false
    }
  }

  private fun file() = File(folder.root, "link-data.key")

  @Test
  fun theSameKeyComesBackAndIsNotStoredPlain() {
    val first = DataKey(file(), Flip()).load()
    assertEquals(32, first.size)
    assertFalse(file().readBytes().contentEquals(first))
    assertArrayEquals(first, DataKey(file(), Flip()).load())
  }

  @Test
  fun aLostKeystoreKeyMakesANewDataKey() {
    val wrapper = Flip()
    val first = DataKey(file(), wrapper).load()
    wrapper.lost = true
    val second = DataKey(file(), wrapper).load()
    assertFalse(first.contentEquals(second))
    assertArrayEquals(second, DataKey(file(), wrapper).load())
  }

  @Test
  fun aDamagedFileMakesANewDataKey() {
    file().writeBytes(byteArrayOf(1, 2, 3))
    assertEquals(32, DataKey(file(), Flip()).load().size)
  }
}
