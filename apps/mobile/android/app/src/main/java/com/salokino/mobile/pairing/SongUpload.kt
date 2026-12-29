package com.salokino.mobile.pairing

import java.io.InputStream
import java.util.concurrent.TimeUnit
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.MultipartBody
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okio.BufferedSink
import okio.source

/** Sends a stream once, telling how many percent of `length` bytes are out. */
private class SongBody(
    private val type: String,
    private val length: Long,
    private val open: () -> InputStream,
    private val onProgress: (Int) -> Unit,
) : RequestBody() {
    override fun contentType() = type.toMediaTypeOrNull()

    override fun contentLength() = length

    // A half-sent song is never replayed on a new connection.
    override fun isOneShot() = true

    override fun writeTo(sink: BufferedSink) {
        var sent = 0L
        var told = -1
        open().source().use { source ->
            while (true) {
                val read = source.read(sink.buffer, 64 * 1024L)
                if (read == -1L) break
                sink.emitCompleteSegments()
                sent += read
                val percent = if (length > 0) (sent * 100 / length).toInt() else 0
                if (percent != told) {
                    told = percent
                    onProgress(percent)
                }
            }
        }
    }
}

/** A client for a long upload: no overall limit, but no long silence. */
fun pinnedUploadClient(endpoint: Endpoint, pin: String): OkHttpClient =
    pinnedClient(endpoint, pin)
        .newBuilder()
        .callTimeout(0, TimeUnit.SECONDS)
        .writeTimeout(30, TimeUnit.SECONDS)
        .readTimeout(30, TimeUnit.SECONDS)
        .build()

/** `POST /share/song`. `length` is -1 when the phone does not know it. */
fun songRequest(
    endpoint: Endpoint,
    token: String,
    name: String,
    type: String,
    length: Long,
    open: () -> InputStream,
    onProgress: (Int) -> Unit,
): Request = Request.Builder()
    .url(url(endpoint, "/api/v1/share/song"))
    .header("Authorization", "Bearer $token")
    // Lets the TV refuse before the song is sent.
    .header("Expect", "100-continue")
    .post(
        MultipartBody.Builder()
            .setType(MultipartBody.FORM)
            .addFormDataPart("file", name, SongBody(type, length, open, onProgress))
            .build(),
    )
    .build()
