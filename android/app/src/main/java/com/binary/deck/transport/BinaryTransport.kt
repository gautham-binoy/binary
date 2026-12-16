package com.binary.deck.transport

import com.binary.deck.model.BinaryJson
import com.binary.deck.model.ClientMessage
import com.binary.deck.model.ScreenFramePacket
import com.binary.deck.model.ServerMessage

interface TransportCallbacks {
    fun onConnected(transportLabel: String)
    fun onDisconnected(reason: String)
    fun onServerMessage(message: ServerMessage)
    fun onScreenFrame(frame: ScreenFramePacket)
    fun onError(message: String)
}

interface BinaryTransport {
    val label: String
    fun send(message: ClientMessage)
    fun close()
}

fun encodeClientMessage(message: ClientMessage): String {
    return BinaryJson.encodeToString(ClientMessage.serializer(), message)
}

fun decodeServerMessage(rawJson: String): ServerMessage? {
    return runCatching {
        BinaryJson.decodeFromString(ServerMessage.serializer(), rawJson)
    }.onFailure {
        android.util.Log.w("BinaryTransport", "Failed to decode server message: ${it.message}")
    }.getOrNull()
}
