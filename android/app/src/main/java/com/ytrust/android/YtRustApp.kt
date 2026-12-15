package com.ytrust.android

import android.app.ActivityManager
import android.app.Application
import android.content.ComponentCallbacks2
import coil3.ImageLoader
import coil3.PlatformContext
import coil3.SingletonImageLoader
import coil3.disk.DiskCache
import coil3.memory.MemoryCache
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import coil3.request.crossfade
import coil3.size.Precision
import com.ytrust.android.data.AppNetwork
import com.ytrust.android.data.YtRepository
import com.ytrust.android.diag.AndroidDiagnostics
import com.ytrust.android.player.YtPlayerController
import okio.Path.Companion.toOkioPath
import java.io.File

class YtRustApp : Application(), SingletonImageLoader.Factory {
    lateinit var repository: YtRepository
        private set

    val playerController: YtPlayerController by lazy {
        YtPlayerController(this, repository)
    }

    override fun onCreate() {
        super.onCreate()
        AndroidDiagnostics.installHandlers(this)
        repository = YtRepository(this)
        repository.prewarmInBackground()
    }

    override fun newImageLoader(context: PlatformContext): ImageLoader {
        val am = getSystemService(ACTIVITY_SERVICE) as? ActivityManager
        val memPercent = if (am?.isLowRamDevice == true) 0.10 else 0.15
        val cacheDir = File(context.cacheDir, "image_cache").apply { mkdirs() }
        return ImageLoader.Builder(context)
            .components {
                add(
                    OkHttpNetworkFetcherFactory(
                        callFactory = { AppNetwork.sharedOkHttp },
                    ),
                )
            }
            .memoryCache {
                MemoryCache.Builder()
                    .maxSizePercent(context, memPercent)
                    .build()
            }
            .diskCache {
                DiskCache.Builder()
                    .directory(cacheDir.toOkioPath())
                    .maxSizeBytes(64L * 1024L * 1024L)
                    .build()
            }
            .precision(Precision.INEXACT)
            .crossfade(120)
            .build()
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW ||
            level >= ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN
        ) {
            runCatching {
                val mem = SingletonImageLoader.get(this).memoryCache
                if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL) {
                    mem?.clear()
                } else {
                    mem?.trimToSize((mem.maxSize * 0.4).toLong())
                }
            }
        }
    }
}
