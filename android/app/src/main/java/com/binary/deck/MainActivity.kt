package com.binary.deck

import android.content.Intent
import android.content.pm.ActivityInfo
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.binary.deck.state.DeckViewModel
import com.binary.deck.ui.BinaryTheme
import com.binary.deck.ui.ConnectionSheet
import com.binary.deck.ui.DeckScreen

class MainActivity : ComponentActivity() {
    private val vm: DeckViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        vm.handleUsbIntent(intent)

        setContent {
            var showConnection by remember { mutableStateOf(false) }

            LaunchedEffect(vm.landscapeLocked) {
                requestedOrientation = if (vm.landscapeLocked) {
                    ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                } else {
                    ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR
                }
            }

            LaunchedEffect(vm.screenActive) {
                val controller = WindowCompat.getInsetsController(window, window.decorView)
                controller.systemBarsBehavior =
                    WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                if (vm.screenActive) {
                    controller.hide(WindowInsetsCompat.Type.systemBars())
                } else {
                    controller.show(WindowInsetsCompat.Type.systemBars())
                }
            }

            BinaryTheme(themeConfig = vm.themeConfig) {
                DeckScreen(
                    vm = vm,
                    onOpenConnection = { showConnection = true },
                )

                if (showConnection) {
                    ConnectionSheet(
                        vm = vm,
                        onDismiss = { showConnection = false },
                    )
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        vm.handleUsbIntent(intent)
    }
}
