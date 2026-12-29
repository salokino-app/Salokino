package com.salokino.mobile.pairing

import java.io.IOException
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.Socket
import java.net.UnknownHostException
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLPeerUnverifiedException
import javax.net.ssl.SSLSocket
import javax.net.ssl.X509TrustManager
import okhttp3.Dns
import okhttp3.OkHttpClient
import okhttp3.internal.tls.OkHostnameVerifier

/** Where the TV answers, and the TLS name its certificate must carry. */
data class Endpoint(val address: String, val port: Int, val host: String)

private val PIN = Regex("^[0-9a-f]{64}$")

/** SHA-256 of the DER certificate, as 64 hexadecimal digits. */
fun fingerprintOf(certificate: X509Certificate): String =
    MessageDigest.getInstance("SHA-256")
        .digest(certificate.encoded)
        .joinToString("") { "%02x".format(it) }

/**
 * Accepts exactly one certificate: the pinned one, within its dates. The chain
 * of public authorities plays no part (ADR-006).
 */
private class PinnedTrust(private val pin: String) : X509TrustManager {
    override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {
        val leaf = chain.firstOrNull() ?: throw CertificateException("no certificate")
        leaf.checkValidity()
        if (fingerprintOf(leaf) != pin) throw CertificateException("not the paired certificate")
    }

    override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) =
        throw CertificateException("no client certificates")

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

/** Accepts any certificate, for the probe that only reads its fingerprint. */
private class ProbeTrust : X509TrustManager {
    override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) = Unit
    override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) =
        throw CertificateException("no client certificates")

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

private fun context(trust: X509TrustManager) =
    SSLContext.getInstance("TLS").apply { init(null, arrayOf(trust), SecureRandom()) }

/**
 * Reads the fingerprint of the certificate the TV presents, to be compared by
 * the user. Nothing is sent over this connection, which is closed at once.
 */
fun probe(endpoint: Endpoint): String {
    val raw = Socket()
    try {
        raw.connect(InetSocketAddress(endpoint.address, endpoint.port), 10_000)
        raw.soTimeout = 10_000
        // The host name is sent as SNI.
        val socket = context(ProbeTrust()).socketFactory
            .createSocket(raw, endpoint.host, endpoint.port, true) as SSLSocket
        socket.startHandshake()
        val leaf = socket.session.peerCertificates.first() as X509Certificate
        leaf.checkValidity()
        if (!OkHostnameVerifier.verify(endpoint.host, leaf)) {
            throw SSLPeerUnverifiedException("the certificate names another host")
        }
        return fingerprintOf(leaf)
    } finally {
        raw.close()
    }
}

/**
 * A client that reaches `endpoint` and only trusts the pinned certificate. The
 * URL keeps the TLS name, so it is checked, and resolves to the discovered
 * address. It fails closed: there is no way to build it without a valid pin.
 */
fun pinnedClient(endpoint: Endpoint, pin: String): OkHttpClient {
    require(PIN.matches(pin)) { "no certificate fingerprint" }
    val trust = PinnedTrust(pin)
    return OkHttpClient.Builder()
        .sslSocketFactory(context(trust).socketFactory, trust)
        .dns(object : Dns {
            override fun lookup(hostname: String): List<InetAddress> {
                if (hostname != endpoint.host) throw UnknownHostException(hostname)
                return listOf(InetAddress.getByName(endpoint.address))
            }
        })
        .proxy(Proxy.NO_PROXY)
        // A redirect could take the token elsewhere.
        .followRedirects(false)
        .followSslRedirects(false)
        .connectTimeout(10, TimeUnit.SECONDS)
        .callTimeout(15, TimeUnit.SECONDS)
        .build()
}

/** Tells a certificate or name mismatch apart from an unreachable TV. */
fun isCertificateProblem(error: Throwable): Boolean =
    generateSequence(error) { it.cause }
        .take(8)
        .any { it is CertificateException || it is SSLPeerUnverifiedException }

/** The URL of an API path on the TV. */
fun url(endpoint: Endpoint, path: String): String {
    if (!path.startsWith("/api/v1/")) throw IOException("not an API path")
    return "https://${endpoint.host}:${endpoint.port}$path"
}

/**
 * A client for the event socket: no overall time limit, and pings so that a
 * connection lost without a word is noticed.
 */
fun pinnedSocketClient(endpoint: Endpoint, pin: String): OkHttpClient =
    pinnedClient(endpoint, pin)
        .newBuilder()
        .callTimeout(0, TimeUnit.SECONDS)
        .pingInterval(20, TimeUnit.SECONDS)
        .build()
