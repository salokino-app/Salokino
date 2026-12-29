package com.salokino.mobile.pairing

import java.util.concurrent.TimeUnit
import okhttp3.Request
import okhttp3.mockwebserver.MockResponse
import okhttp3.mockwebserver.MockWebServer
import okhttp3.tls.HandshakeCertificates
import okhttp3.tls.HeldCertificate
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

private const val HOST = "salokino-0a1b2c3d.local"

class PinnedTvTest {
    private val server = MockWebServer()

    private fun serve(certificate: HeldCertificate): Endpoint {
        val tls = HandshakeCertificates.Builder().heldCertificate(certificate).build()
        server.useHttps(tls.sslSocketFactory(), false)
        server.enqueue(MockResponse().setBody("ok"))
        server.start()
        return Endpoint("127.0.0.1", server.port, HOST)
    }

    private fun certificate(name: String = HOST, expired: Boolean = false): HeldCertificate {
        val builder = HeldCertificate.Builder().commonName(name).addSubjectAlternativeName(name)
        if (expired) {
            val now = System.currentTimeMillis()
            builder.validityInterval(now - 2 * DAY, now - DAY)
        }
        return builder.build()
    }

    private fun get(endpoint: Endpoint, pin: String) =
        pinnedClient(endpoint, pin)
            .newCall(
                Request.Builder()
                    .url(url(endpoint, "/api/v1/state"))
                    .header("Authorization", "Bearer secret")
                    .build(),
            )
            .execute()
            .use { it.body!!.string() }

    private fun assertRefused(endpoint: Endpoint, pin: String) {
        try {
            get(endpoint, pin)
            fail("the certificate was accepted")
        } catch (error: Exception) {
            assertTrue(error.toString(), isCertificateProblem(error))
        }
        // Nothing, and so no token, reached the server.
        assertNull(server.takeRequest(200, TimeUnit.MILLISECONDS))
    }

    @After
    fun stop() = server.shutdown()

    @Test
    fun `reaches the TV whose certificate is pinned`() {
        val certificate = certificate()
        val endpoint = serve(certificate)
        assertEquals(fingerprintOf(certificate.certificate), probe(endpoint))
        assertEquals("ok", get(endpoint, fingerprintOf(certificate.certificate)))
    }

    @Test
    fun `refuses another certificate`() {
        assertRefused(serve(certificate()), fingerprintOf(certificate().certificate))
    }

    @Test
    fun `refuses the pinned certificate under another name`() {
        val certificate = certificate("other.local")
        assertRefused(serve(certificate), fingerprintOf(certificate.certificate))
    }

    @Test
    fun `refuses an expired certificate`() {
        val certificate = certificate(expired = true)
        assertRefused(serve(certificate), fingerprintOf(certificate.certificate))
    }

    @Test(expected = IllegalArgumentException::class)
    fun `cannot be used without a pin`() {
        pinnedClient(Endpoint("127.0.0.1", 1, HOST), "")
    }

    private companion object {
        const val DAY = 24L * 60 * 60 * 1000
    }
}
