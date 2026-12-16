package com.binary.deck.ui

import android.annotation.SuppressLint
import android.graphics.Bitmap
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.VolumeOff
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.CastConnected
import androidx.compose.material.icons.rounded.Link
import androidx.compose.material.icons.rounded.Monitor
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.ScreenRotation
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Widgets
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.binary.deck.model.DockItem
import com.binary.deck.model.ShortcutItem
import com.binary.deck.model.WidgetConfig
import com.binary.deck.model.WidgetKind
import com.binary.deck.state.DeckViewModel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private enum class DeckPage(val title: String) {
    WidgetsHome("Widgets"),
    ControlsAndDock("Controls & Dock"),
    Screen("Screen"),
}

@Composable
fun DeckScreen(
    vm: DeckViewModel,
    onOpenConnection: () -> Unit,
) {
    val pagesConfig = vm.pagesConfig
    val enabledPages = remember(pagesConfig, vm.screenConfig.enabled) {
        buildList {
            if (pagesConfig.showWidgetsHome) add(DeckPage.WidgetsHome)
            if (pagesConfig.showControlsDockPage) add(DeckPage.ControlsAndDock)
            if (pagesConfig.showScreenPage && vm.screenConfig.enabled) add(DeckPage.Screen)
        }.ifEmpty { listOf(DeckPage.WidgetsHome) }
    }

    val pagerState = rememberPagerState(pageCount = { enabledPages.size })
    val scope = rememberCoroutineScope()
    val currentPage = enabledPages.getOrElse(pagerState.currentPage) { enabledPages.first() }
    val fullscreenStream = currentPage == DeckPage.Screen && vm.screenActive

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .then(
                if (fullscreenStream) Modifier else Modifier.statusBarsPadding().navigationBarsPadding()
            ),
    ) {
        if (!fullscreenStream) {
            CompactTopBar(
                vm = vm,
                pages = enabledPages,
                currentPageIndex = pagerState.currentPage,
                onSelectPage = { idx ->
                    scope.launch { pagerState.animateScrollToPage(idx) }
                },
                onOpenConnection = onOpenConnection,
            )
        }

        HorizontalPager(
            state = pagerState,
            userScrollEnabled = !fullscreenStream,
            modifier = Modifier.weight(1f).fillMaxWidth(),
        ) { idx ->
            when (enabledPages[idx]) {
                DeckPage.WidgetsHome -> WidgetsHomePage(vm)
                DeckPage.ControlsAndDock -> ControlsAndDockPage(vm)
                DeckPage.Screen -> SecondaryScreen(vm)
            }
        }
    }
}

@Composable
private fun CompactTopBar(
    vm: DeckViewModel,
    pages: List<DeckPage>,
    currentPageIndex: Int,
    onSelectPage: (Int) -> Unit,
    onOpenConnection: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 5.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier
                .clip(RoundedCornerShape(10.dp))
                .clickable(onClick = onOpenConnection)
                .padding(horizontal = 6.dp, vertical = 4.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(if (vm.connected) Color(0xFF22C55E) else Color(0xFF64748B)),
            )
            Spacer(Modifier.width(7.dp))
            Text(
                text = if (vm.connected) vm.hostName else "Disconnected",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }

        Row(
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            pages.forEachIndexed { index, page ->
                val selected = index == currentPageIndex
                Surface(
                    color = if (selected) {
                        MaterialTheme.colorScheme.primary.copy(alpha = 0.22f)
                    } else {
                        MaterialTheme.colorScheme.surface
                    },
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier
                        .clip(RoundedCornerShape(12.dp))
                        .clickable { onSelectPage(index) },
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Icon(
                            imageVector = when (page) {
                                DeckPage.WidgetsHome -> Icons.Rounded.Widgets
                                DeckPage.ControlsAndDock -> Icons.Rounded.Apps
                                DeckPage.Screen -> Icons.Rounded.Monitor
                            },
                            contentDescription = null,
                            tint = if (selected) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            },
                            modifier = Modifier.size(15.dp),
                        )
                        Text(
                            text = page.title,
                            style = MaterialTheme.typography.labelMedium,
                            color = if (selected) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            },
                        )
                    }
                }
            }
        }

        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            IconButton(
                onClick = { vm.toggleLandscapeLock() },
                modifier = Modifier.size(34.dp),
            ) {
                Icon(
                    Icons.Rounded.ScreenRotation,
                    contentDescription = "Toggle Landscape",
                    tint = if (vm.landscapeLocked) {
                        MaterialTheme.colorScheme.primary
                    } else {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    },
                    modifier = Modifier.size(18.dp),
                )
            }
            IconButton(
                onClick = onOpenConnection,
                modifier = Modifier.size(34.dp),
            ) {
                Icon(
                    if (vm.connected) Icons.Rounded.CastConnected else Icons.Rounded.Link,
                    contentDescription = "Connection",
                    tint = if (vm.connected) Color(0xFF22C55E) else MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}

// ==========================================
// PAGE 0: HOME — AUTO-ALIGNED & RESIZED WIDGETS
// ==========================================
@SuppressLint("UnusedBoxWithConstraintsScope")
@Composable
private fun WidgetsHomePage(vm: DeckViewModel) {
    val enabledWidgets = vm.widgets.filter { it.enabled }

    if (enabledWidgets.isEmpty()) {
        Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
                text = "No widgets enabled on Linux host",
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        return
    }

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 12.dp, vertical = 8.dp),
    ) {
        val isLandscape = maxWidth > maxHeight
        val maxCols = if (isLandscape) 3 else 2

        if (enabledWidgets.size <= 6) {
            val rows = remember(enabledWidgets, isLandscape) {
                partitionBalancedRows(enabledWidgets, maxCols, isLandscape)
            }
            Column(
                modifier = Modifier.fillMaxSize(),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                rows.forEach { rowWidgets ->
                    Row(
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        rowWidgets.forEach { widget ->
                            AdaptiveWidgetCard(
                                widget = widget,
                                vm = vm,
                                modifier = Modifier.weight(1f).fillMaxHeight(),
                            )
                        }
                    }
                }
            }
        } else {
            val rows = remember(enabledWidgets, maxCols) {
                enabledWidgets.chunked(maxCols)
            }
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                rows.forEach { rowWidgets ->
                    Row(
                        modifier = Modifier.fillMaxWidth().height(170.dp),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        rowWidgets.forEach { widget ->
                            AdaptiveWidgetCard(
                                widget = widget,
                                vm = vm,
                                modifier = Modifier.weight(1f).fillMaxHeight(),
                            )
                        }
                    }
                }
            }
        }
    }
}

private fun partitionBalancedRows(
    widgets: List<WidgetConfig>,
    maxCols: Int,
    isLandscape: Boolean,
): List<List<WidgetConfig>> {
    if (!isLandscape && widgets.size <= 3) {
        return widgets.map { listOf(it) }
    }
    return when (widgets.size) {
        1 -> listOf(widgets)
        2 -> if (isLandscape) listOf(widgets) else widgets.map { listOf(it) }
        3 -> if (isLandscape) listOf(widgets) else listOf(widgets.take(2), widgets.drop(2))
        4 -> listOf(widgets.take(2), widgets.drop(2))
        5 -> if (isLandscape) listOf(widgets.take(3), widgets.drop(3)) else widgets.chunked(2)
        else -> widgets.chunked(maxCols)
    }
}

@Composable
private fun AdaptiveWidgetCard(
    widget: WidgetConfig,
    vm: DeckViewModel,
    modifier: Modifier = Modifier,
) {
    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        shape = RoundedCornerShape(18.dp),
        modifier = modifier,
    ) {
        Column(
            modifier = Modifier.fillMaxSize().padding(14.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = widget.title,
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Box(
                modifier = Modifier.weight(1f).fillMaxWidth(),
                contentAlignment = Alignment.CenterStart,
            ) {
                Column(modifier = Modifier.fillMaxWidth()) {
                    when (widget.kind) {
                        WidgetKind.Clock -> ClockWidgetContent()
                        WidgetKind.SystemStats -> SystemStatsWidgetContent(vm)
                        WidgetKind.MediaPlayer -> MediaWidgetContent(vm)
                        WidgetKind.VolumeControl -> VolumeWidgetContent(vm)
                        WidgetKind.Workspaces -> WorkspacesCompactContent(vm)
                        WidgetKind.QuickActions -> ShortcutsGridContent(vm.shortcuts, vm)
                        WidgetKind.CustomCommand -> CustomWidgetContent(widget, vm)
                    }
                }
            }
        }
    }
}

// ==========================================
// PAGE 1: SHORTCUTS, CONTROLS, WORKSPACES & APP DOCK
// ==========================================
@SuppressLint("UnusedBoxWithConstraintsScope")
@Composable
private fun ControlsAndDockPage(vm: DeckViewModel) {
    val pages = vm.pagesConfig
    val showLeftPane =
        pages.showWorkspaces || pages.showMediaControls || pages.showVolumeControl || pages.showShortcuts

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 12.dp, vertical = 8.dp),
    ) {
        val isLandscape = maxWidth > maxHeight
        if (isLandscape && showLeftPane && pages.showAppDock) {
            Row(
                modifier = Modifier.fillMaxSize(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                ControlsAndWorkspacesPane(
                    vm = vm,
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .verticalScroll(rememberScrollState()),
                )
                AppDockPane(
                    vm = vm,
                    modifier = Modifier.weight(1.05f).fillMaxHeight(),
                )
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (showLeftPane) {
                    ControlsAndWorkspacesPane(
                        vm = vm,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                if (pages.showAppDock) {
                    AppDockPane(
                        vm = vm,
                        modifier = Modifier.fillMaxWidth().height(250.dp),
                    )
                }
            }
        }
    }
}

@Composable
private fun ControlsAndWorkspacesPane(
    vm: DeckViewModel,
    modifier: Modifier = Modifier,
) {
    val pages = vm.pagesConfig
    Column(
        modifier = modifier,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (pages.showWorkspaces) {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Workspaces",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        vm.windows?.activeTitle?.let { title ->
                            Text(
                                text = title,
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.primary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.padding(start = 8.dp),
                            )
                        }
                    }
                    WorkspacesCompactContent(vm, showTitleLine = false)
                }
            }
        }

        if (pages.showMediaControls || pages.showVolumeControl) {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
                    verticalArrangement = Arrangement.spacedBy(2.dp),
                ) {
                    if (pages.showMediaControls) {
                        MediaWidgetContent(vm, compact = true)
                    }
                    if (pages.showVolumeControl) {
                        VolumeWidgetContent(vm, compact = true)
                    }
                }
            }
        }

        if (pages.showShortcuts && vm.shortcuts.isNotEmpty()) {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
                shape = RoundedCornerShape(16.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = "Shortcuts",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    ShortcutsGridContent(vm.shortcuts, vm)
                }
            }
        }
    }
}

@SuppressLint("UnusedBoxWithConstraintsScope")
@Composable
private fun AppDockPane(
    vm: DeckViewModel,
    modifier: Modifier = Modifier,
) {
    val dock = vm.dockConfig
    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        shape = RoundedCornerShape(18.dp),
        modifier = modifier,
    ) {
        BoxWithConstraints(modifier = Modifier.fillMaxSize().padding(12.dp)) {
            val cols = (maxWidth.value / 76f).toInt().coerceIn(3, 6)
            Column(modifier = Modifier.fillMaxSize()) {
                Text(
                    text = "App Dock",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(Modifier.height(8.dp))
                LazyVerticalGrid(
                    columns = GridCells.Fixed(cols),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxSize(),
                ) {
                    items(dock.items, key = { it.id }) { item ->
                        DockIconTile(
                            item = item,
                            bitmap = vm.iconBitmaps[item.id],
                            iconSizeDp = dock.iconSizeDp.coerceIn(42, 62),
                            showLabel = dock.showLabels,
                            onClick = { vm.sendDockAction(item.id) },
                        )
                    }
                }
            }
        }
    }
}

// ==========================================
// WIDGET & CONTROL CONTENTS
// ==========================================
@Composable
private fun ClockWidgetContent() {
    var now by remember { mutableStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            now = System.currentTimeMillis()
            delay(1000)
        }
    }
    val timeFmt = remember { SimpleDateFormat("HH:mm", Locale.getDefault()) }
    val secFmt = remember { SimpleDateFormat("ss", Locale.getDefault()) }
    val dateFmt = remember { SimpleDateFormat("EEE, MMM d", Locale.getDefault()) }
    Row(verticalAlignment = Alignment.Bottom) {
        Text(
            text = timeFmt.format(Date(now)),
            style = MaterialTheme.typography.displayMedium,
            fontWeight = FontWeight.Bold,
        )
        Spacer(Modifier.width(5.dp))
        Text(
            text = secFmt.format(Date(now)),
            style = MaterialTheme.typography.titleLarge,
            color = MaterialTheme.colorScheme.primary,
            modifier = Modifier.padding(bottom = 6.dp),
        )
    }
    Spacer(Modifier.height(4.dp))
    Text(
        text = dateFmt.format(Date(now)),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
}

@Composable
private fun SystemStatsWidgetContent(vm: DeckViewModel) {
    val s = vm.stats
    if (s == null) {
        Text("Waiting for Linux host...", style = MaterialTheme.typography.bodySmall)
        return
    }
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            "CPU ${s.cpuPercent.toInt()}%",
            style = MaterialTheme.typography.titleLarge,
            fontWeight = FontWeight.SemiBold,
        )
        s.tempC?.let {
            Text(
                "${it.toInt()}°C",
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.primary,
            )
        }
    }
    Spacer(Modifier.height(8.dp))
    LinearProgressIndicator(
        progress = { (s.cpuPercent / 100f).coerceIn(0f, 1f) },
        modifier = Modifier.fillMaxWidth().height(8.dp).clip(RoundedCornerShape(4.dp)),
    )
    Spacer(Modifier.height(10.dp))
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(
            String.format(Locale.US, "RAM %.1f / %.0f GB", s.memUsedGb, s.memTotalGb),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            String.format(Locale.US, "↓%.0f ↑%.0f KB/s", s.netDownKbps, s.netUpKbps),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun MediaWidgetContent(vm: DeckViewModel, compact: Boolean = false) {
    val m = vm.media
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = m?.title ?: "Nothing playing",
                style = if (compact) MaterialTheme.typography.titleSmall else MaterialTheme.typography.titleMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = listOfNotNull(m?.artist, m?.player).joinToString(" • ").ifBlank { "Idle" },
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        Row {
            IconButton(
                onClick = { vm.sendMediaAction("previous") },
                modifier = if (compact) Modifier.size(34.dp) else Modifier,
            ) {
                Icon(Icons.Rounded.SkipPrevious, contentDescription = "Previous")
            }
            IconButton(
                onClick = { vm.sendMediaAction("play_pause") },
                modifier = if (compact) Modifier.size(34.dp) else Modifier,
            ) {
                Icon(
                    if (m?.status == "Playing") Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    contentDescription = "Play or Pause",
                    tint = MaterialTheme.colorScheme.primary,
                )
            }
            IconButton(
                onClick = { vm.sendMediaAction("next") },
                modifier = if (compact) Modifier.size(34.dp) else Modifier,
            ) {
                Icon(Icons.Rounded.SkipNext, contentDescription = "Next")
            }
        }
    }
}

@Composable
private fun VolumeWidgetContent(vm: DeckViewModel, compact: Boolean = false) {
    val m = vm.media
    val vol = (m?.volumePercent ?: 50).toFloat()
    val muted = m?.muted ?: false
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.fillMaxWidth().then(if (compact) Modifier.height(34.dp) else Modifier),
    ) {
        IconButton(
            onClick = { vm.sendMediaAction("toggle_mute") },
            modifier = if (compact) Modifier.size(32.dp) else Modifier,
        ) {
            Icon(
                if (muted) Icons.AutoMirrored.Rounded.VolumeOff else Icons.AutoMirrored.Rounded.VolumeUp,
                contentDescription = "Toggle mute",
                tint = if (muted) Color(0xFFF43F5E) else MaterialTheme.colorScheme.primary,
                modifier = if (compact) Modifier.size(18.dp) else Modifier,
            )
        }
        Slider(
            value = vol,
            onValueChange = { vm.sendMediaAction("set_volume", it) },
            valueRange = 0f..100f,
            modifier = Modifier.weight(1f),
        )
        Text("${vol.toInt()}%", style = MaterialTheme.typography.labelMedium)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun WorkspacesCompactContent(
    vm: DeckViewModel,
    showTitleLine: Boolean = true,
) {
    val workspaces = vm.windows?.workspaces?.takeIf { it.isNotEmpty() }
        ?: (1..6).map { com.binary.deck.model.WorkspaceInfo(it.toString(), it.toString(), false, 0) }

    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        workspaces.forEach { ws ->
            val active = ws.active
            Surface(
                onClick = { vm.sendWindowAction("switch_workspace", ws.id) },
                color = if (active) {
                    MaterialTheme.colorScheme.primary.copy(alpha = 0.25f)
                } else {
                    MaterialTheme.colorScheme.surfaceVariant
                },
                border = if (active) BorderStroke(1.dp, MaterialTheme.colorScheme.primary) else null,
                shape = RoundedCornerShape(10.dp),
            ) {
                Text(
                    text = ws.name,
                    style = MaterialTheme.typography.labelLarge,
                    fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                    color = if (active) {
                        MaterialTheme.colorScheme.primary
                    } else {
                        MaterialTheme.colorScheme.onSurface
                    },
                    modifier = Modifier.padding(horizontal = 13.dp, vertical = 6.dp),
                )
            }
        }
    }
    if (showTitleLine) {
        vm.windows?.activeTitle?.let {
            Spacer(Modifier.height(4.dp))
            Text(
                text = it,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ShortcutsGridContent(
    shortcuts: List<ShortcutItem>,
    vm: DeckViewModel,
) {
    val haptic = LocalHapticFeedback.current
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        shortcuts.forEach { sc ->
            val tint = parseHexColor(sc.colorHex)
            Surface(
                onClick = {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    vm.sendShortcut(sc)
                },
                color = MaterialTheme.colorScheme.surfaceVariant,
                shape = RoundedCornerShape(10.dp),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 11.dp, vertical = 7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(tint),
                    )
                    Text(
                        text = sc.label,
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                }
            }
        }
    }
}

@Composable
private fun CustomWidgetContent(widget: WidgetConfig, vm: DeckViewModel) {
    val output = vm.customWidgetOutputs[widget.id] ?: "Tap refresh"
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = output,
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.weight(1f),
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
        )
        IconButton(onClick = { vm.sendWidgetAction(widget.id, "run_custom") }) {
            Icon(Icons.Rounded.Refresh, contentDescription = "Refresh")
        }
    }
}

@Composable
private fun DockIconTile(
    item: DockItem,
    bitmap: Bitmap?,
    iconSizeDp: Int,
    showLabel: Boolean,
    onClick: () -> Unit,
) {
    val haptic = LocalHapticFeedback.current
    val tileColor = parseHexColor(item.colorHex)
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier = Modifier
            .clip(RoundedCornerShape(14.dp))
            .clickable {
                haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                onClick()
            }
            .padding(4.dp),
    ) {
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(iconSizeDp.dp)
                .clip(RoundedCornerShape(14.dp))
                .background(tileColor.copy(alpha = 0.20f)),
        ) {
            if (bitmap != null) {
                Image(
                    bitmap = bitmap.asImageBitmap(),
                    contentDescription = item.label,
                    modifier = Modifier.size((iconSizeDp - 10).dp),
                )
            } else {
                Text(
                    text = item.label.take(2).uppercase(),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                    color = tileColor,
                )
            }
        }
        if (showLabel) {
            Spacer(Modifier.height(4.dp))
            Text(
                text = item.label,
                style = MaterialTheme.typography.labelSmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
