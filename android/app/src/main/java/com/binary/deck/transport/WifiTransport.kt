package com.binary.deck.transport

import com.binary.deck.model.ClientMessage
import com.binary.deck.model.decodeScreenPacket
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import java.util.concurrent.TimeUnit

class WifiTransport(
    private val host: String,
    private val port: Int,
    private val callbacks: TransportCallbacks,
) : BinaryTransport {

    override val label: String = "Wi-Fi ($host:$port)"

    private val client = OkHttpClient.Builder()
        .pingInterval(15, TimeUnit.SECONDS)
        .connectTimeout(6, TimeUnit.SECONDS)
        .readTimeout(0, TimeUnit.MILLISECONDS)
        .build()

    private var webSocket: WebSocket? = null

    fun connect() {
        val req = Request.Builder()
            .url("ws://$host:$port/ws")
            .build()

        webSocket = client.newWebSocket(req, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                callbacks.onConnected(label)
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                decodeServerMessage(text)?.let { callbacks.onServerMessage(it) }
            }

            override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
                decodeScreenPacket(bytes.toByteArray())?.let { callbacks.onScreenFrame(it) }
            }

            override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                webSocket.close(1000, null)
            }

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                callbacks.onDisconnected(reason.ifBlank { "Closed" })
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                callbacks.onError(t.message ?: "Wi-Fi connection failed")
                callbacks.onDisconnected(t.message ?: "Disconnected")
            }
        })
    }

    override fun send(message: ClientMessage) {
        val json = encodeClientMessage(message)
        webSocket?.send(json)
    }

    override fun close() {
        runCatching { webSocket?.close(1000, "Client closed") }
        webSocket = null
        client.dispatcher.executorService.shutdown()
    }
}
