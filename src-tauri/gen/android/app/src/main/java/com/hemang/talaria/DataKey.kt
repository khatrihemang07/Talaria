package com.hemang.talaria

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Encrypts the data key with a key that never leaves the phone's secure hardware. */
interface Wrapper {
  fun wrap(plain: ByteArray): ByteArray

  fun unwrap(wrapped: ByteArray): ByteArray

  /** Throws the wrapping key away, so the next `wrap` makes a new one. */
  fun reset()
}

/**
 * The random key the saved copy is encrypted with, stored wrapped in the app's private files. If it
 * cannot be read back (the Keystore key was lost or invalidated) a new one is made: the old saved
 * copy can then not be read and starts empty.
 */
class DataKey(private val file: File, private val wrapper: Wrapper) {
  @Synchronized
  fun load(): ByteArray {
    read()?.let { return it }
    wrapper.reset()
    val key = ByteArray(SIZE).also { SecureRandom().nextBytes(it) }
    val temporary = File(file.path + ".tmp")
    temporary.writeBytes(wrapper.wrap(key))
    if (!temporary.renameTo(file)) error("The key could not be stored.")
    return key
  }

  private fun read(): ByteArray? =
    try {
      if (!file.exists()) null else wrapper.unwrap(file.readBytes()).takeIf { it.size == SIZE }
    } catch (e: Exception) {
      null
    }

  private companion object {
    const val SIZE = 32
  }
}

/** AES-256-GCM in the Android Keystore. The wrapped form is the 12 byte IV and then the result. */
class KeystoreWrapper(private val alias: String = "talaria_link") : Wrapper {
  private val store = KeyStore.getInstance(PROVIDER).apply { load(null) }

  override fun wrap(plain: ByteArray): ByteArray {
    val cipher = Cipher.getInstance(TRANSFORM)
    cipher.init(Cipher.ENCRYPT_MODE, key())
    return cipher.iv + cipher.doFinal(plain)
  }

  override fun unwrap(wrapped: ByteArray): ByteArray {
    val key = store.getKey(alias, null) as? SecretKey ?: error("The key is gone.")
    val cipher = Cipher.getInstance(TRANSFORM)
    cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, wrapped, 0, IV))
    return cipher.doFinal(wrapped, IV, wrapped.size - IV)
  }

  override fun reset() {
    if (store.containsAlias(alias)) store.deleteEntry(alias)
  }

  private fun key(): SecretKey {
    (store.getKey(alias, null) as? SecretKey)?.let { return it }
    val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER)
    generator.init(
      KeyGenParameterSpec.Builder(
        alias,
        KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
      )
        .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
        .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
        .setKeySize(256)
        .build()
    )
    return generator.generateKey()
  }

  private companion object {
    const val PROVIDER = "AndroidKeyStore"
    const val TRANSFORM = "AES/GCM/NoPadding"
    const val IV = 12
  }
}
