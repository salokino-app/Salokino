package com.salokino.mobile.pairing

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import com.facebook.react.bridge.ActivityEventListener
import com.facebook.react.bridge.Arguments
import com.facebook.react.bridge.Promise
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.bridge.ReactContextBaseJavaModule
import com.facebook.react.bridge.ReactMethod
import com.facebook.react.bridge.ReadableMap
import com.facebook.react.modules.core.DeviceEventManagerModule
import com.google.zxing.client.android.Intents
import com.google.zxing.integration.android.IntentIntegrator
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener

private const val PICK_AUDIO = 0x5A10

/**
 * HTTPS to the TV with its pinned certificate, the fingerprint probe and the
 * QR scanner. Errors carry a code only: no request, proof or token is logged
 * or quoted.
 */
class TlsModule(context: ReactApplicationContext) :
    ReactContextBaseJavaModule(context), ActivityEventListener {

    private val work = Executors.newCachedThreadPool()
    private var scan: Promise? = null
    private var pick: Promise? = null
    private val sockets = ConcurrentHashMap<Int, WebSocket>()

    init {
        context.addActivityEventListener(this)
    }

    override fun getName() = "SalokinoTls"

    private fun endpoint(map: ReadableMap) =
        Endpoint(map.getString("address")!!, map.getInt("port"), map.getString("host")!!)

    private fun run(promise: Promise, block: () -> Any?) {
        work.execute {
            try {
                promise.resolve(block())
            } catch (error: Exception) {
                val code = if (isCertificateProblem(error)) "certificate" else "network"
                promise.reject(code, "The TV could not be reached.")
            }
        }
    }

    @ReactMethod
    fun probe(tv: ReadableMap, promise: Promise) = run(promise) { probe(endpoint(tv)) }

    @ReactMethod
    fun request(
        tv: ReadableMap,
        pin: String,
        method: String,
        path: String,
        token: String?,
        body: String?,
        promise: Promise,
    ) = run(promise) {
        val target = endpoint(tv)
        val payload = when {
            body != null -> body.toRequestBody("application/json".toMediaType())
            method == "POST" || method == "PUT" -> "".toRequestBody(null)
            else -> null
        }
        val request = Request.Builder().url(url(target, path)).method(method, payload)
        if (token != null) request.header("Authorization", "Bearer $token")
        pinnedClient(target, pin).newCall(request.build()).execute().use { response ->
            val result = Arguments.createMap()
            result.putInt("status", response.code)
            result.putString("body", response.body?.string() ?: "")
            result
        }
    }

    private fun emit(id: Int, type: String, text: String? = null, code: Int = 0) {
        if (!reactApplicationContext.hasActiveReactInstance()) return
        val event = Arguments.createMap()
        event.putInt("id", id)
        event.putString("type", type)
        if (text != null) event.putString("text", text)
        event.putInt("code", code)
        reactApplicationContext
            .getJSModule(DeviceEventManagerModule.RCTDeviceEventEmitter::class.java)
            .emit("salokinoSocket", event)
    }

    /**
     * Opens `/api/v1/events`. `id` is chosen by the caller and tags the events:
     * `open`, `message`, then one `closed` with the close code, the HTTP status
     * of a refused upgrade, or 0.
     */
    @ReactMethod
    fun openEvents(id: Int, tv: ReadableMap, pin: String, token: String) {
        try {
            val target = endpoint(tv)
            val request = Request.Builder()
                .url(url(target, "/api/v1/events"))
                .header("Authorization", "Bearer $token")
                .build()
            val listener = object : WebSocketListener() {
                override fun onOpen(webSocket: WebSocket, response: Response) = emit(id, "open")

                override fun onMessage(webSocket: WebSocket, text: String) =
                    emit(id, "message", text)

                override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                    webSocket.close(1000, null)
                    if (sockets.remove(id) != null) emit(id, "closed", code = code)
                }

                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                    if (sockets.remove(id) != null) {
                        emit(id, "closed", code = response?.code ?: 0)
                    }
                }
            }
            sockets[id] = pinnedSocketClient(target, pin).newWebSocket(request, listener)
        } catch (error: Exception) {
            emit(id, "closed")
        }
    }

    @ReactMethod
    fun closeEvents(id: Int) {
        sockets.remove(id)?.cancel()
    }

    // Required by NativeEventEmitter.
    @ReactMethod
    fun addListener(event: String) = Unit

    @ReactMethod
    fun removeListeners(count: Int) = Unit

    /** Resolves with `{uri, name, size}` of an audio file, or null. */
    @ReactMethod
    fun pickAudio(promise: Promise) {
        val activity = reactApplicationContext.getCurrentActivity()
        if (activity == null || pick != null) {
            promise.reject("picker", "The file picker could not be opened.")
            return
        }
        pick = promise
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType("audio/*")
            .putExtra(
                Intent.EXTRA_MIME_TYPES,
                arrayOf("audio/mpeg", "audio/ogg", "audio/wav", "audio/x-wav"),
            )
        try {
            activity.startActivityForResult(intent, PICK_AUDIO)
        } catch (error: ActivityNotFoundException) {
            pick = null
            promise.reject("picker", "The file picker could not be opened.")
        }
    }

    private fun picked(uri: Uri?) {
        val promise = pick ?: return
        pick = null
        if (uri == null) {
            promise.resolve(null)
            return
        }
        val resolver = reactApplicationContext.contentResolver
        var name = "song"
        var size = -1L
        resolver.query(uri, null, null, null, null)?.use { cursor ->
            if (cursor.moveToFirst()) {
                val named = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                val sized = cursor.getColumnIndex(OpenableColumns.SIZE)
                if (named >= 0) name = cursor.getString(named) ?: name
                if (sized >= 0 && !cursor.isNull(sized)) size = cursor.getLong(sized)
            }
        }
        val result = Arguments.createMap()
        result.putString("uri", uri.toString())
        result.putString("name", name)
        result.putString("type", resolver.getType(uri) ?: "audio/mpeg")
        result.putDouble("size", size.toDouble())
        promise.resolve(result)
    }

    /** Sends a picked file, emitting `salokinoUpload` with the percentage. */
    @ReactMethod
    fun uploadSong(
        tv: ReadableMap,
        pin: String,
        token: String,
        song: ReadableMap,
        promise: Promise,
    ) = run(promise) {
        val target = endpoint(tv)
        val uri = Uri.parse(song.getString("uri")!!)
        // Only what the picker gave: never a path of this app.
        require(uri.scheme == "content") { "not a picked file" }
        val request = songRequest(
            target,
            token,
            song.getString("name")!!,
            song.getString("type")!!,
            song.getDouble("size").toLong(),
            { reactApplicationContext.contentResolver.openInputStream(uri)!! },
        ) { percent ->
            if (reactApplicationContext.hasActiveReactInstance()) {
                reactApplicationContext
                    .getJSModule(DeviceEventManagerModule.RCTDeviceEventEmitter::class.java)
                    .emit("salokinoUpload", percent)
            }
        }
        pinnedUploadClient(target, pin).newCall(request).execute().use { response ->
            val result = Arguments.createMap()
            result.putInt("status", response.code)
            result.putString("body", response.body?.string() ?: "")
            result
        }
    }

    /** Resolves with the text of a QR code, or null when the user leaves. */
    @ReactMethod
    fun scanQr(prompt: String, promise: Promise) {
        val activity = reactApplicationContext.getCurrentActivity()
        if (activity == null || scan != null) {
            promise.reject("scan", "The scanner could not be opened.")
            return
        }
        scan = promise
        activity.runOnUiThread {
            IntentIntegrator(activity)
                .setDesiredBarcodeFormats(IntentIntegrator.QR_CODE)
                .setPrompt(prompt)
                .setBeepEnabled(false)
                .setOrientationLocked(false)
                .initiateScan()
        }
    }

    override fun onActivityResult(activity: Activity, requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == PICK_AUDIO) {
            picked(if (resultCode == Activity.RESULT_OK) data?.data else null)
            return
        }
        val result = IntentIntegrator.parseActivityResult(requestCode, resultCode, data) ?: return
        val promise = scan ?: return
        scan = null
        if (data?.getBooleanExtra(Intents.Scan.MISSING_CAMERA_PERMISSION, false) == true) {
            promise.reject("camera_denied", "The camera is not allowed.")
        } else {
            promise.resolve(result.contents)
        }
    }

    override fun onNewIntent(intent: Intent) = Unit

    override fun invalidate() {
        reactApplicationContext.removeActivityEventListener(this)
        sockets.values.forEach { it.cancel() }
        sockets.clear()
        work.shutdownNow()
        super.invalidate()
    }
}
