package com.salokino.mobile.discovery

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Handler
import android.os.Looper

private const val SERVICE_TYPE = "_salokino._tcp"

/** A resolved service, with its TXT attributes as sent: the screen validates them. */
data class Found(
    val name: String,
    val address: String,
    val port: Int,
    val attributes: Map<String, String>,
)

enum class Failure { PERMISSION, NETWORK, FAILED }

/**
 * Browses `_salokino._tcp` with NsdManager (ADR-007). Every callback is handled
 * on the main thread. Services are resolved one at a time, which Android
 * requires before API 34. A change of local network starts over.
 */
class Discovery(
    context: Context,
    private val onServices: (List<Found>) -> Unit,
    private val onFailure: (Failure) -> Unit,
) {
    private val nsd = context.getSystemService(Context.NSD_SERVICE) as NsdManager
    private val connectivity =
        context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
    private val main = Handler(Looper.getMainLooper())

    private val found = LinkedHashMap<String, Found>()
    private val pending = ArrayDeque<NsdServiceInfo>()
    private var resolving = false
    private var listener: NsdManager.DiscoveryListener? = null
    private var networkCallback: ConnectivityManager.NetworkCallback? = null
    private var network: Network? = null

    fun start() = main.post {
        stopNow()
        watchNetwork()
        browse()
    }

    fun stop() = main.post { stopNow() }

    private fun stopNow() {
        networkCallback?.let { runCatching { connectivity.unregisterNetworkCallback(it) } }
        networkCallback = null
        network = null
        stopBrowsing()
    }

    private fun stopBrowsing() {
        // Unset first: callbacks of the old listener are ignored from here on.
        val old = listener
        listener = null
        old?.let { runCatching { nsd.stopServiceDiscovery(it) } }
        found.clear()
        pending.clear()
        resolving = false
    }

    private fun watchNetwork() {
        // NsdManager only reaches the local network: follow Wi-Fi and Ethernet.
        val request = NetworkRequest.Builder()
            .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
            .addTransportType(NetworkCapabilities.TRANSPORT_ETHERNET)
            .build()
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(available: Network) {
                main.post {
                    if (networkCallback !== this) return@post
                    val previous = network
                    network = available
                    if (previous != available) restart()
                }
            }

            override fun onLost(lost: Network) {
                main.post {
                    if (networkCallback !== this || network != lost) return@post
                    network = null
                    stopBrowsing()
                    onFailure(Failure.NETWORK)
                }
            }
        }
        try {
            connectivity.registerNetworkCallback(request, callback)
            networkCallback = callback
        } catch (error: SecurityException) {
            onFailure(Failure.PERMISSION)
        }
    }

    private fun restart() {
        stopBrowsing()
        onServices(emptyList())
        browse()
    }

    private fun browse() {
        val discovery = object : NsdManager.DiscoveryListener {
            override fun onStartDiscoveryFailed(type: String, code: Int) {
                main.post {
                    if (listener !== this) return@post
                    listener = null
                    onFailure(failure(code))
                }
            }

            override fun onStopDiscoveryFailed(type: String, code: Int) = Unit
            override fun onDiscoveryStarted(type: String) = Unit
            override fun onDiscoveryStopped(type: String) = Unit

            override fun onServiceFound(service: NsdServiceInfo) {
                main.post {
                    if (listener !== this) return@post
                    pending.removeAll { it.serviceName == service.serviceName }
                    pending.add(service)
                    resolveNext()
                }
            }

            override fun onServiceLost(service: NsdServiceInfo) {
                main.post {
                    if (listener !== this) return@post
                    pending.removeAll { it.serviceName == service.serviceName }
                    if (found.remove(service.serviceName) != null) publish()
                }
            }
        }
        listener = discovery
        try {
            nsd.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, discovery)
        } catch (error: SecurityException) {
            listener = null
            onFailure(Failure.PERMISSION)
        } catch (error: IllegalArgumentException) {
            listener = null
            onFailure(Failure.FAILED)
        }
    }

    // resolveService is deprecated from API 34 but works on every supported one.
    @Suppress("DEPRECATION")
    private fun resolveNext() {
        if (resolving) return
        val service = pending.removeFirstOrNull() ?: return
        val session = listener ?: return
        resolving = true
        val resolution = object : NsdManager.ResolveListener {
            override fun onResolveFailed(info: NsdServiceInfo, code: Int) {
                main.post {
                    if (listener !== session) return@post
                    resolving = false
                    resolveNext()
                }
            }

            override fun onServiceResolved(info: NsdServiceInfo) {
                main.post {
                    if (listener !== session) return@post
                    resolving = false
                    val address = info.host?.hostAddress
                    if (address != null) {
                        found[info.serviceName] = Found(
                            info.serviceName,
                            address,
                            info.port,
                            info.attributes.mapValues { (_, value) ->
                                value?.toString(Charsets.UTF_8) ?: ""
                            },
                        )
                        publish()
                    }
                    resolveNext()
                }
            }
        }
        try {
            nsd.resolveService(service, resolution)
        } catch (error: RuntimeException) {
            resolving = false
            resolveNext()
        }
    }

    private fun publish() = onServices(found.values.toList())

    private fun failure(code: Int) =
        // FAILURE_PERMISSION_DENIED, added in a recent Android release.
        if (code == 6) Failure.PERMISSION else Failure.FAILED
}
