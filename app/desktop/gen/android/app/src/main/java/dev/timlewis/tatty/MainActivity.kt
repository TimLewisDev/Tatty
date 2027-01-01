package dev.timlewis.tatty

import android.content.res.Configuration
import android.os.Bundle
import android.view.View
import androidx.activity.enableEdgeToEdge
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    keepClearOfBars(findViewById(android.R.id.content))
  }

  // Switching between light and dark doesn't restart the app, so the bars and the
  // strip behind them have to follow here.
  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    enableEdgeToEdge()
    window.setBackgroundDrawableResource(R.color.page)
  }

  // Keeps the pages clear of the system bars, the camera and the keyboard. CSS could do
  // it too, but not on older phones.
  private fun keepClearOfBars(root: View) {
    ViewCompat.setOnApplyWindowInsetsListener(root) { view, windowInsets ->
      val types = WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
      val insets = windowInsets.getInsets(types)
      val keyboard = windowInsets.getInsets(WindowInsetsCompat.Type.ime()).bottom
      view.setPadding(insets.left, insets.top, insets.right, maxOf(insets.bottom, keyboard))
      // The pages must not add the same space again.
      WindowInsetsCompat.Builder(windowInsets)
        .setInsets(types, Insets.NONE)
        .setInsets(WindowInsetsCompat.Type.ime(), Insets.NONE)
        .build()
    }
  }
}
