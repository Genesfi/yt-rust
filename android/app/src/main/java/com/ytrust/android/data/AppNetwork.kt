package com.ytrust.android.data

import android.content.Context
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.database.StandaloneDatabaseProvider
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.HttpDataSource
import androidx.media3.datasource.cache.CacheDataSource
import androidx.media3.datasource.cache.CacheWriter
import androidx.media3.datasource.cache.LeastRecentlyUsedCacheEvictor
import androidx.media3.datasource.cache.SimpleCache
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.exoplayer.upstream.LoadErrorHandlingPolicy
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import okhttp3.ConnectionPool
import okhttp3.Dispatcher
import okhttp3.Dns
import okhttp3.OkHttpClient
import java.io.File
import java.net.Inet4Address
import java.net.InetAddress
import java.util.concurrent.TimeUnit

object AppNetwork {
    private const val MAX_MEDIA_CACHE_BYTES = 120L * 1024L * 1024L

    /**
     * Prefers IPv4 ahead of IPv6 on dual-stack networks so HLS/direct `googlevideo.com` requests
     * match the IPv4-signed stream URLs produced by `yt-core`'s IPv4-first player client, while
     * automatically falling back to IPv6 on IPv6-only cellular/Wi-Fi networks.
     */
    private val preferIpv4Dns = object : Dns {
        override fun lookup(hostname: String): List<InetAddress> {
            val all = Dns.SYSTEM.lookup(hostname)
            if (all.size <= 1) return all
            val v4 = all.filterIsInstance<Inet4Address>()
            if (v4.isEmpty() || v4.size == all.size) return all
            val rest = all.filterNot { it is Inet4Address }
            return v4 + rest
        }
    }

    /** Shared client for UI thumbnails (Coil) and lightweight non-streaming calls. */
    val sharedOkHttp: OkHttpClient by lazy {
        val dispatcher = Dispatcher().apply {
            maxRequests = 40
            maxRequestsPerHost = 12
        }
        OkHttpClient.Builder()
            .dispatcher(dispatcher)
            .connectionPool(ConnectionPool(16, 5, TimeUnit.MINUTES))
            .connectTimeout(8, TimeUnit.SECONDS)
            .readTimeout(10, TimeUnit.SECONDS)
            .writeTimeout(12, TimeUnit.SECONDS)
            .retryOnConnectionFailure(true)
            .build()
    }

    /**
     * Dedicated client for ExoPlayer media streaming so scrolling thumbnails never starve
     * playback sockets, with IPv4-first DNS matching Rust InnerTube and generous read timeouts
     * that outlast upstream chunk retries in `StreamProxy`.
     */
    val mediaOkHttp: OkHttpClient by lazy {
        val dispatcher = Dispatcher().apply {
            maxRequests = 32
            maxRequestsPerHost = 16
        }
        OkHttpClient.Builder()
            .dispatcher(dispatcher)
            .dns(preferIpv4Dns)
            .connectionPool(ConnectionPool(16, 5, TimeUnit.MINUTES))
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(15, TimeUnit.SECONDS)
            .writeTimeout(15, TimeUnit.SECONDS)
            .retryOnConnectionFailure(true)
            .build()
    }

    /**
     * Evicts idle pooled TCP/TLS sockets so requests after a Wi-Fi/Cellular handoff
     * immediately open fresh connections on the new default network instead of hanging.
     */
    fun resetConnectionPools() {
        runCatching { mediaOkHttp.connectionPool.evictAll() }
        runCatching { sharedOkHttp.connectionPool.evictAll() }
    }

    @Volatile
    private var mediaCacheInstance: SimpleCache? = null

    @OptIn(UnstableApi::class)
    fun getMediaCache(context: Context): SimpleCache {
        mediaCacheInstance?.let { return it }
        return synchronized(this) {
            mediaCacheInstance?.let { return@synchronized it }
            val dir = File(context.applicationContext.cacheDir, "media_cache").apply { mkdirs() }
            val dbProvider = StandaloneDatabaseProvider(context.applicationContext)
            SimpleCache(dir, LeastRecentlyUsedCacheEvictor(MAX_MEDIA_CACHE_BYTES), dbProvider).also {
                mediaCacheInstance = it
            }
        }
    }

    @OptIn(UnstableApi::class)
    fun buildLoadErrorHandlingPolicy(minRetryCount: Int = 5): LoadErrorHandlingPolicy =
        object : DefaultLoadErrorHandlingPolicy(minRetryCount) {
            override fun getRetryDelayMsFor(
                loadErrorInfo: LoadErrorHandlingPolicy.LoadErrorInfo,
            ): Long {
                var cause: Throwable? = loadErrorInfo.exception
                while (cause != null) {
                    if (cause is HttpDataSource.InvalidResponseCodeException) {
                        val code = cause.responseCode
                        val host = cause.dataSpec.uri.host
                        if ((host == "127.0.0.1" || host == "localhost") &&
                            (code == 403 || code == 404 || code == 410)
                        ) {
                            return C.TIME_UNSET
                        }
                        if ((code == 403 || code == 410) && loadErrorInfo.errorCount > 1) {
                            return C.TIME_UNSET
                        }
                        break
                    }
                    cause = cause.cause
                }
                return super.getRetryDelayMsFor(loadErrorInfo)
            }
        }

    @OptIn(UnstableApi::class)
    fun buildHttpDataSourceFactory(userAgent: String): OkHttpDataSource.Factory =
        OkHttpDataSource.Factory(mediaOkHttp)
            .setUserAgent(userAgent)

    @OptIn(UnstableApi::class)
    fun buildCachedDataSourceFactory(
        context: Context,
        userAgent: String,
        useCache: Boolean,
    ): DataSource.Factory {
        val upstream = buildHttpDataSourceFactory(userAgent)
        if (!useCache) return upstream
        return CacheDataSource.Factory()
            .setCache(getMediaCache(context))
            .setUpstreamDataSourceFactory(upstream)
            .setFlags(CacheDataSource.FLAG_IGNORE_CACHE_ON_ERROR)
    }

    @OptIn(UnstableApi::class)
    suspend fun precacheUrlPrefix(
        context: Context,
        url: String,
        userAgent: String,
        maxBytes: Long,
    ) = withContext(Dispatchers.IO) {
        if (url.isBlank() || url.contains(".m3u8", ignoreCase = true) || maxBytes <= 0L) return@withContext
        val cache = getMediaCache(context)
        val cacheDs = CacheDataSource.Factory()
            .setCache(cache)
            .setUpstreamDataSourceFactory(buildHttpDataSourceFactory(userAgent))
            .setFlags(CacheDataSource.FLAG_IGNORE_CACHE_ON_ERROR)
            .createDataSource()
        val dataSpec = DataSpec.Builder()
            .setUri(url)
            .setPosition(0L)
            .setLength(maxBytes)
            .build()
        val ctx = currentCoroutineContext()
        try {
            val writer = CacheWriter(
                cacheDs,
                dataSpec,
                null,
            ) { _, _, _ ->
                if (!ctx.isActive) {
                    throw CancellationException("Shorts precache cancelled")
                }
            }
            writer.cache()
        } catch (ce: CancellationException) {
            throw ce
        } catch (_: Exception) {
            // Best-effort prefetch only
        }
    }

    fun getMediaCacheBytes(context: Context): Long {
        val dir = File(context.applicationContext.cacheDir, "media_cache")
        return dirSizeBytes(dir)
    }

    @OptIn(UnstableApi::class)
    fun clearMediaCache(context: Context) {
        val dir = File(context.applicationContext.cacheDir, "media_cache")
        runCatching {
            val cache = mediaCacheInstance
            if (cache != null) {
                cache.keys.toList().forEach { key -> cache.removeResource(key) }
            } else {
                dir.deleteRecursively()
            }
        }
    }

    fun dirSizeBytes(file: File): Long {
        if (!file.exists()) return 0L
        if (file.isFile) return file.length()
        return file.listFiles()?.sumOf { dirSizeBytes(it) } ?: 0L
    }
}
