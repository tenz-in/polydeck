package com.polydeck.plus

internal object AndroidFilter {
    @Volatile private var available = false

    init { System.loadLibrary("polydeck_filter") }

    @JvmStatic external fun nativeInitialize(ads: String, trackers: String): Boolean
    @JvmStatic external fun nativeInitializeBundled(): Boolean
    @JvmStatic external fun nativeInitializeDebugFixture(): Boolean
    @JvmStatic external fun nativeShouldBlock(
        requestUrl: String,
        sourceUrl: String,
        resourceType: String,
        method: String,
        adsEnabled: Boolean,
        trackersEnabled: Boolean,
    ): Boolean
    @JvmStatic external fun nativeCosmeticStylesheet(documentUrl: String): String

    fun initializeBundled(): Boolean = nativeInitializeBundled().also { available = it }
    fun initializeDebugFixture(): Boolean = nativeInitializeDebugFixture().also { available = it }
    fun initialize(ads: String, trackers: String): Boolean = nativeInitialize(ads, trackers).also { available = it }
    fun isAvailable(): Boolean = available
}
