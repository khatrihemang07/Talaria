package com.hemang.talaria

import java.io.File
import org.junit.Assert.assertTrue
import org.junit.Test

class ManifestTest {
  // A change not named here makes the activity again: the page loads afresh and opens on Home.
  @Test
  fun aChangeOfTextOrDisplayKeepsTheActivity() {
    // Unit tests run in the module's own folder.
    val manifest = File("src/main/AndroidManifest.xml").readText()
    val kept = Regex("android:configChanges=\"([^\"]*)\"").find(manifest)!!.groupValues[1].split("|")
    for (change in listOf("fontScale", "fontWeightAdjustment", "density", "layoutDirection")) {
      assertTrue(change, change in kept)
    }
  }
}
