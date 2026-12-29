package com.salokino.mobile

import com.facebook.react.BaseReactPackage
import com.facebook.react.bridge.NativeModule
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.module.model.ReactModuleInfo
import com.facebook.react.module.model.ReactModuleInfoProvider
import com.salokino.mobile.discovery.DiscoveryModule
import com.salokino.mobile.pairing.TlsModule

/** The native modules of the app itself, created when first used. */
class SalokinoPackage : BaseReactPackage() {
    private val modules: Map<String, (ReactApplicationContext) -> NativeModule> = mapOf(
        "SalokinoDiscovery" to ::DiscoveryModule,
        "SalokinoTls" to ::TlsModule,
    )

    override fun getModule(name: String, reactContext: ReactApplicationContext): NativeModule? =
        modules[name]?.invoke(reactContext)

    override fun getReactModuleInfoProvider() = ReactModuleInfoProvider {
        modules.keys.associateWith { name ->
            ReactModuleInfo(
                name,
                name,
                false, // canOverrideExistingModule
                false, // needsEagerInit
                false, // isCxxModule
                false, // isTurboModule
            )
        }
    }
}
