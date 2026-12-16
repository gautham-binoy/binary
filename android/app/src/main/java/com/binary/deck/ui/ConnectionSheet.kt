package com.binary.deck.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Computer
import androidx.compose.material.icons.rounded.Usb
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.binary.deck.model.ProtocolConstants
import com.binary.deck.state.DeckViewModel

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ConnectionSheet(
    vm: DeckViewModel,
    onDismiss: () -> Unit,
) {
    val hosts by vm.discoveredHosts.collectAsState()

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = MaterialTheme.colorScheme.surface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = "Connect to Linux Host",
                style = MaterialTheme.typography.titleLarge,
            )

            Text(
                text = "Works over Wi-Fi or USB cable without Developer Options.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            if (vm.connected) {
                Card(
                    colors = CardDefaults.cardColors(
                        containerColor = MaterialTheme.colorScheme.surfaceVariant,
                    ),
                    shape = RoundedCornerShape(14.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column {
                            Text(vm.hostName, style = MaterialTheme.typography.titleMedium)
                            Text(
                                vm.transportLabel,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.primary,
                            )
                        }
                        OutlinedButton(onClick = { vm.disconnect() }) {
                            Text("Disconnect")
                        }
                    }
                }
            }

            // USB AOA Card
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant,
                ),
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(Icons.Rounded.Usb, contentDescription = null)
                        Spacer(Modifier.width(10.dp))
                        Column {
                            Text("USB Cable (AOA)", style = MaterialTheme.typography.titleSmall)
                            Text(
                                "Plug in USB with Binary Host running",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    Button(onClick = {
                        vm.connectUsb()
                        onDismiss()
                    }) {
                        Text("Connect")
                    }
                }
            }

            // Discovered Wi-Fi Hosts
            Text(
                text = "Discovered on Wi-Fi",
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            if (hosts.isEmpty()) {
                Text(
                    text = "Scanning local network (_binarydeck._tcp)...",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            } else {
                hosts.forEach { host ->
                    Card(
                        colors = CardDefaults.cardColors(
                            containerColor = MaterialTheme.colorScheme.surfaceVariant,
                        ),
                        shape = RoundedCornerShape(12.dp),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(12.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Icon(Icons.Rounded.Computer, contentDescription = null)
                                Spacer(Modifier.width(10.dp))
                                Column {
                                    Text(host.name, style = MaterialTheme.typography.titleSmall)
                                    Text(
                                        "${host.host}:${host.port}",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                            }
                            Button(onClick = {
                                vm.connectWifi(host.host, host.port)
                                onDismiss()
                            }) {
                                Icon(Icons.Rounded.Wifi, contentDescription = null)
                                Spacer(Modifier.width(6.dp))
                                Text("Join")
                            }
                        }
                    }
                }
            }

            // Manual IP entry
            Text(
                text = "Manual Wi-Fi Address",
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = vm.manualHost,
                    onValueChange = { vm.manualHost = it },
                    label = { Text("Linux IP") },
                    singleLine = true,
                    modifier = Modifier.weight(1.7f),
                )
                OutlinedTextField(
                    value = vm.manualPort,
                    onValueChange = { vm.manualPort = it },
                    label = { Text("Port") },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
                Button(onClick = {
                    val p = vm.manualPort.toIntOrNull() ?: ProtocolConstants.DEFAULT_PORT
                    vm.connectWifi(vm.manualHost.trim(), p)
                    onDismiss()
                }) {
                    Text("Go")
                }
            }

            Spacer(Modifier.height(18.dp))
        }
    }
}
