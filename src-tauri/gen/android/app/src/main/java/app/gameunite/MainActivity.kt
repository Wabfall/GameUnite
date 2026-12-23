package app.gameunite

import android.graphics.Color
import android.os.Bundle
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.activity.OnBackPressedCallback
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import app.gameunite.android.GuAndroidPlugin

/** `--ink` of the default theme: what is seen around Android's navigation bar. */
private const val BACKGROUND = 0xFF0B0C10.toInt()

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // The screens are dark: light icons on Android's own bar, without its grey veil.
    enableEdgeToEdge(navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT))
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
    WindowCompat.setDecorFitsSystemWindows(window, false)
    window.decorView.setBackgroundColor(BACKGROUND)
    // Full screen until the interface says it is used by touch (`setImmersive`).
    GuAndroidPlugin.showBars(window, navigation = false)
    // Edge to edge, Android no longer makes room for the keyboard (it covered the text fields),
    // nor for its navigation bar when it is shown: the page stops above or beside them.
    ViewCompat.setOnApplyWindowInsetsListener(findViewById(android.R.id.content)) { view, insets ->
      val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
      val bar = insets.getInsets(WindowInsetsCompat.Type.navigationBars())
      val bottom = maxOf(keyboard, bar.bottom)
      if (view.paddingLeft != bar.left || view.paddingRight != bar.right || view.paddingBottom != bottom) {
        view.setPadding(bar.left, 0, bar.right, bottom)
      }
      // Taken into account here: the page must not leave that room a second time.
      insets.inset(bar.left, 0, bar.right, bar.bottom)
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
