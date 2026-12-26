package com.hemang.talaria

/** What the phone calls itself, apart from Android so it can be tested. */
object DeviceName {
  /** The name its owner chose, else its Bluetooth name, else who made it and which model. */
  fun of(chosen: String?, bluetooth: String?, manufacturer: String, model: String): String {
    chosen?.takeIf { it.isNotBlank() }?.let { return it }
    bluetooth?.takeIf { it.isNotBlank() }?.let { return it }
    if (manufacturer.isBlank() || model.startsWith(manufacturer, ignoreCase = true)) return model
    return "${manufacturer.replaceFirstChar { it.uppercase() }} $model"
  }
}
