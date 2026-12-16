package com.binary.deck.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.DesktopWindows
import androidx.compose.material.icons.rounded.FlipToFront
import androidx.compose.material.icons.rounded.Monitor
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.binary.deck.model.ScreenMode
import com.binary.deck.state.DeckViewModel

@Composable
fun SecondaryScreen(vm: DeckViewModel) {
    if (!vm.screenActive) {
        ScreenModeLauncher(vm)
        return
    }

    var boxSize by remember { mutableStateOf(IntSize(1, 1)) }
    var rightClickMode by remember { mutableStateOf(false) }
    var menuExpanded by remember { mutableStateOf(false) }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
            .onSizeChanged { boxSize = it }
            .pointerInput(boxSize, rightClickMode) {
                detectTapGestures { offset ->
                    val xNorm = (offset.x / boxSize.width.coerceAtLeast(1)).coerceIn(0f, 1f)
                    val yNorm = (offset.y / boxSize.height.coerceAtLeast(1)).coerceIn(0f, 1f)
                    vm.sendScreenInput(
                        event = "tap",
                        xNorm = xNorm,
                        yNorm = yNorm,
                        button = if (rightClickMode) 3 else 1,
                    )
                }
            }
            .pointerInput(boxSize) {
                detectDragGestures(
                    onDragStart = { offset ->
                        val xNorm = (offset.x / boxSize.width.coerceAtLeast(1)).coerceIn(0f, 1f)
                        val yNorm = (offset.y / boxSize.height.coerceAtLeast(1)).coerceIn(0f, 1f)
                        vm.sendScreenInput("down", xNorm, yNorm)
                    },
                    onDragEnd = {
                        vm.sendScreenInput("up", 0.5f, 0.5f)
                    },
                    onDrag = { change, _ ->
                        val xNorm = (change.position.x / boxSize.width.coerceAtLeast(1)).coerceIn(0f, 1f)
                        val yNorm = (change.position.y / boxSize.height.coerceAtLeast(1)).coerceIn(0f, 1f)
                        vm.sendScreenInput("move", xNorm, yNorm)
                    },
                )
            },
        contentAlignment = Alignment.Center,
    ) {
        val frame = vm.screenFrame
        if (frame != null) {
            Image(
                bitmap = frame.asImageBitmap(),
                contentDescription = "Secondary Linux Display",
                contentScale = ContentScale.Fit,
                modifier = Modifier.fillMaxSize(),
            )
        } else {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    Icons.Rounded.Monitor,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.size(48.dp),
                )
                Text(
                    text = vm.screenBackendMsg ?: "Starting secondary display stream...",
                    color = Color.White,
                )
            }
        }

        // Corner menu: shrunk to a small button in the corner until tapped
        Box(
            modifier = Modifier
                .align(Alignment.TopEnd)
                .padding(12.dp),
        ) {
            AnimatedVisibility(
                visible = !menuExpanded,
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                Surface(
                    onClick = { menuExpanded = true },
                    color = Color(0x990F172A),
                    shape = CircleShape,
                    modifier = Modifier.size(36.dp),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            Icons.Rounded.Tune,
                            contentDescription = "Display Controls",
                            tint = Color.White.copy(alpha = 0.9f),
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }
            }

            AnimatedVisibility(
                visible = menuExpanded,
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                Surface(
                    color = Color(0xDE0F172A),
                    shape = RoundedCornerShape(22.dp),
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        FilledTonalButton(
                            onClick = {
                                menuExpanded = false
                                vm.stopSecondaryScreen()
                            },
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                        ) {
                            Text("Stop", style = MaterialTheme.typography.labelMedium)
                        }
                        FilledTonalButton(
                            onClick = {
                                menuExpanded = false
                                vm.startSecondaryScreen(ScreenMode.Extend)
                            },
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                        ) {
                            Text("Extend", style = MaterialTheme.typography.labelMedium)
                        }
                        FilledTonalButton(
                            onClick = {
                                menuExpanded = false
                                vm.startSecondaryScreen(ScreenMode.Mirror)
                            },
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                        ) {
                            Text("Mirror", style = MaterialTheme.typography.labelMedium)
                        }
                        FilledTonalButton(
                            onClick = { rightClickMode = !rightClickMode },
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                        ) {
                            Text(
                                if (rightClickMode) "R-Click" else "L-Click",
                                style = MaterialTheme.typography.labelMedium,
                            )
                        }
                        IconButton(
                            onClick = { menuExpanded = false },
                            modifier = Modifier.size(30.dp),
                        ) {
                            Icon(
                                Icons.Rounded.Close,
                                contentDescription = "Collapse",
                                tint = Color.White,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ScreenModeLauncher(vm: DeckViewModel) {
    val sc = vm.screenConfig
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(20.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = "Secondary Display",
            style = MaterialTheme.typography.headlineSmall,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            text = "${sc.width}x${sc.height} @ ${sc.fps} FPS • Swipe left to return to Dock",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(16.dp))
        Row(
            modifier = Modifier.fillMaxWidth(0.9f),
            horizontalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                shape = RoundedCornerShape(18.dp),
                modifier = Modifier.weight(1f),
            ) {
                Column(
                    modifier = Modifier.padding(18.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Icon(
                        Icons.Rounded.DesktopWindows,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(34.dp),
                    )
                    Spacer(Modifier.height(8.dp))
                    Text("Extend Display", style = MaterialTheme.typography.titleMedium)
                    Text(
                        "Virtual monitor (BINARY-1)",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(12.dp))
                    Button(
                        enabled = vm.connected,
                        onClick = { vm.startSecondaryScreen(ScreenMode.Extend) },
                    ) {
                        Text("Start Extend")
                    }
                }
            }

            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                shape = RoundedCornerShape(18.dp),
                modifier = Modifier.weight(1f),
            ) {
                Column(
                    modifier = Modifier.padding(18.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Icon(
                        Icons.Rounded.FlipToFront,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(34.dp),
                    )
                    Spacer(Modifier.height(8.dp))
                    Text("Mirror Screen", style = MaterialTheme.typography.titleMedium)
                    Text(
                        "Mirror primary desktop",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(Modifier.height(12.dp))
                    Button(
                        enabled = vm.connected,
                        onClick = { vm.startSecondaryScreen(ScreenMode.Mirror) },
                    ) {
                        Text("Start Mirror")
                    }
                }
            }
        }
    }
}
