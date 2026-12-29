package com.salokino.mobile.discovery

import com.facebook.react.bridge.Arguments
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.bridge.ReactContextBaseJavaModule
import com.facebook.react.bridge.ReactMethod
import com.facebook.react.modules.core.DeviceEventManagerModule

private const val EVENT = "salokinoDiscovery"

/** Bridges [Discovery] to React Native: `start`, `stop` and one event. */
class DiscoveryModule(context: ReactApplicationContext) : ReactContextBaseJavaModule(context) {
    private val discovery = Discovery(context, ::services, ::failure)

    override fun getName() = "SalokinoDiscovery"

    private fun emit(body: Any) {
        if (!reactApplicationContext.hasActiveReactInstance()) return
        reactApplicationContext
            .getJSModule(DeviceEventManagerModule.RCTDeviceEventEmitter::class.java)
            .emit(EVENT, body)
    }

    private fun services(found: List<Found>) {
        val list = Arguments.createArray()
        for (service in found) {
            val map = Arguments.createMap()
            map.putString("name", service.name)
            map.putString("address", service.address)
            map.putInt("port", service.port)
            val attributes = Arguments.createMap()
            for ((key, value) in service.attributes) attributes.putString(key, value)
            map.putMap("attributes", attributes)
            list.pushMap(map)
        }
        val body = Arguments.createMap()
        body.putArray("services", list)
        emit(body)
    }

    private fun failure(reason: Failure) {
        val body = Arguments.createMap()
        body.putString("failure", reason.name.lowercase())
        emit(body)
    }

    @ReactMethod
    fun start() {
        discovery.start()
    }

    @ReactMethod
    fun stop() {
        discovery.stop()
    }

    // Required by NativeEventEmitter.
    @ReactMethod
    fun addListener(event: String) = Unit

    @ReactMethod
    fun removeListeners(count: Int) = Unit

    override fun invalidate() {
        discovery.stop()
        super.invalidate()
    }
}
