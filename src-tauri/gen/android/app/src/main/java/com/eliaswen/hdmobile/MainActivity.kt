package com.eliaswen.hdmobile

import android.os.Build
import android.os.Bundle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // The page keeps clear of the system bars with env(safe-area-inset-*). The
    // last WebViews for Android 6 and 7 report those as 0, so there the system
    // keeps the page between the bars instead.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      enableEdgeToEdge()
    }
    super.onCreate(savedInstanceState)
  }
}
