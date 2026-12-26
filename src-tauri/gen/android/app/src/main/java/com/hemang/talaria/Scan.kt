package com.hemang.talaria

/** What the scanner's results and failures mean, apart from Android so they can be tested. */
object Scan {
  const val CANCELLED = "Scanning was cancelled."
  const val NO_PLAY_SERVICES =
    "Scanning needs Google Play services, which this phone does not have. Type the code instead."
  const val NOT_DOWNLOADED =
    "The scanner is still being downloaded. Try again in a moment, or type the code."
  const val OUT_OF_DATE =
    "Google Play services needs an update before it can scan. Type the code instead."
  const val NOT_TALARIA = "That is not a Talaria pairing code."
  const val FAILED = "The camera could not scan. Type the code instead."

  private const val PREFIX = "talaria://pair"

  /** The pairing link in what was read, or null for any other code. */
  fun link(read: String?): String? = read?.takeIf { it.startsWith(PREFIX) }

  /** The sentence for an `MlKitException` error code. */
  fun failure(code: Int): String = when (code) {
    // UNAVAILABLE and CODE_SCANNER_UNAVAILABLE: the module is not on the phone yet.
    14, 200 -> NOT_DOWNLOADED
    201 -> CANCELLED
    207 -> OUT_OF_DATE
    else -> FAILED
  }
}
