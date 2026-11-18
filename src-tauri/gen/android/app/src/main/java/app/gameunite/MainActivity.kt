package app.gameunite

import android.os.Bundle
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import app.gameunite.android.GuAndroidPlugin

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    // The system Back gesture or key reaches the interface like a pad B.
    onBackPressedDispatcher.addCallback(
      this,
      object : OnBackPressedCallback(true) {
        override fun handleOnBackPressed() {
          GuAndroidPlugin.handleSystemBack()
        }
      }
    )
    // Immersive full screen: no system bars, a swipe brings them back for a moment.
    WindowCompat.setDecorFitsSystemWindows(window, false)
    WindowInsetsControllerCompat(window, window.decorView).apply {
      hide(WindowInsetsCompat.Type.systemBars())
      systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
    }
  }

  // A gamepad, a TV remote or a joystick: the plugin turns it into `nav` events.
  // Anything else (a keyboard in a text field) keeps its normal behaviour.
  override fun dispatchKeyEvent(event: KeyEvent): Boolean {
    if (GuAndroidPlugin.isPadSource(event.source)) {
      GuAndroidPlugin.handleKey(event)
      return true
    }
    return super.dispatchKeyEvent(event)
  }

  override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
    if (GuAndroidPlugin.isPadSource(event.source)) {
      GuAndroidPlugin.handleMotion(event)
      return true
    }
    return super.dispatchGenericMotionEvent(event)
  }
}
