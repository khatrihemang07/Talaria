package com.hemang.talaria

import org.junit.Assert.assertEquals
import org.junit.Test

class DeviceNameTest {
  @Test
  fun theChosenNameComesFirstThenBluetooth() {
    assertEquals("Desk phone", DeviceName.of("Desk phone", "Other", "acme", "AB1234"))
    assertEquals("Other", DeviceName.of(" ", "Other", "acme", "AB1234"))
  }

  @Test
  fun otherwiseTheMakerAndModel() {
    assertEquals("Acme AB1234", DeviceName.of(null, null, "acme", "AB1234"))
    assertEquals("Acme Nine", DeviceName.of(null, "", "acme", "Acme Nine"))
    assertEquals("AB1234", DeviceName.of(null, null, "", "AB1234"))
  }
}
