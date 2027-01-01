package com.ytrust.android.data

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import com.ytrust.android.BuildConfig
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Request
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.util.Locale
import java.util.concurrent.TimeUnit

enum class UpdateChannel(val prefKey: String) {
    STABLE("stable"),
    BETA("beta");

    companion object {
        fun fromKey(key: String?): UpdateChannel =
            if (key == "beta") BETA else STABLE
    }
}

data class AndroidUpdateInfo(
    val channel: UpdateChannel,
    val tagName: String,
    val releaseTitle: String,
    val isNewer: Boolean,
    val htmlUrl: String,
    val publishedAt: String,
    val body: String,
    val assetName: String?,
    val assetUrl: String?,
    val assetSize: Long,
    val apkVersion: String?,
    val releaseKey: String,
)

enum class InstallApkResult {
    LAUNCHED,
    PERMISSION_REQUESTED,
    FAILED,
}

object AndroidUpdater {
    const val RELEASES_URL = "https://github.com/Genesfi/yt-rust/releases"
    private const val LATEST_API_URL = "https://api.github.com/repos/Genesfi/yt-rust/releases/latest"
    private const val BETA_API_URL = "https://api.github.com/repos/Genesfi/yt-rust/releases/tags/beta"

    private val apkVersionRegex = Regex("""v?(\d+\.\d+\.\d+(?:-[0-9A-Za-z.]+)?)""")

    private val downloadClient by lazy {
        AppNetwork.sharedOkHttp.newBuilder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(60, TimeUnit.SECONDS)
            .writeTimeout(30, TimeUnit.SECONDS)
            .followRedirects(true)
            .followSslRedirects(true)
            .build()
    }

    private data class ParsedSemver(
        val major: Int,
        val minor: Int,
        val patch: Int,
        val preRelease: String?,
    )

    private fun parseSemver(raw: String): ParsedSemver? {
        val clean = raw.trim().trimStart('v', 'V').substringBefore('+')
        val core = clean.substringBefore('-')
        val pre = clean.substringAfter('-', "").takeIf { it.isNotBlank() }
        val parts = core.split('.')
        if (parts.isEmpty()) return null
        val major = parts.getOrNull(0)?.toIntOrNull() ?: return null
        val minor = parts.getOrNull(1)?.toIntOrNull() ?: 0
        val patch = parts.getOrNull(2)?.toIntOrNull() ?: 0
        return ParsedSemver(major, minor, patch, pre)
    }

    private fun comparePreRelease(a: String?, b: String?): Int {
        if (a == null && b == null) return 0
        if (a == null) return 1 // release > pre-release
        if (b == null) return -1
        val aParts = a.split('.')
        val bParts = b.split('.')
        val maxLen = maxOf(aParts.size, bParts.size)
        for (i in 0 until maxLen) {
            val ap = aParts.getOrNull(i) ?: return -1
            val bp = bParts.getOrNull(i) ?: return 1
            val an = ap.toIntOrNull()
            val bn = bp.toIntOrNull()
            val cmp = when {
                an != null && bn != null -> an.compareTo(bn)
                an != null -> -1
                bn != null -> 1
                else -> ap.compareTo(bp, ignoreCase = true)
            }
            if (cmp != 0) return cmp
        }
        return 0
    }

    fun isNewerVersion(current: String, latest: String): Boolean {
        val c = parseSemver(current) ?: return false
        val l = parseSemver(latest) ?: return false
        if (l.major != c.major) return l.major > c.major
        if (l.minor != c.minor) return l.minor > c.minor
        if (l.patch != c.patch) return l.patch > c.patch
        return comparePreRelease(l.preRelease, c.preRelease) > 0
    }

    fun extractApkVersion(assetName: String): String? {
        val base = assetName.removeSuffix(".apk")
        return apkVersionRegex.find(base)?.groupValues?.getOrNull(1)
    }

    private fun pickApkAsset(assetsJson: org.json.JSONArray?): Triple<String, String, Long>? {
        if (assetsJson == null) return null
        val apks = mutableListOf<Triple<String, String, Long>>()
        for (i in 0 until assetsJson.length()) {
            val obj = assetsJson.optJSONObject(i) ?: continue
            val name = obj.optString("name", "")
            val url = obj.optString("browser_download_url", "")
            val size = obj.optLong("size", 0L)
            if (name.endsWith(".apk", ignoreCase = true) && url.isNotBlank()) {
                apks.add(Triple(name, url, size))
            }
        }
        if (apks.isEmpty()) return null
        return apks.firstOrNull { it.first.contains("yt-rust-android", ignoreCase = true) }
            ?: apks.firstOrNull { it.first.contains("android", ignoreCase = true) }
            ?: apks.first()
    }

    suspend fun checkLatestRelease(channel: UpdateChannel): AndroidUpdateInfo =
        withContext(Dispatchers.IO) {
            val apiUrl = if (channel == UpdateChannel.BETA) BETA_API_URL else LATEST_API_URL
            val req = Request.Builder()
                .url(apiUrl)
                .header("User-Agent", "yt-rust-android/${BuildConfig.VERSION_NAME}")
                .header("Accept", "application/vnd.github+json")
                .build()

            downloadClient.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) {
                    throw IllegalStateException("GitHub API returned HTTP ${resp.code}")
                }
                val raw = resp.body?.string().orEmpty()
                val json = JSONObject(raw)
                val tagName = json.optString("tag_name", if (channel == UpdateChannel.BETA) "beta" else "")
                val releaseTitle = json.optString("name", tagName).ifBlank { tagName }
                val htmlUrl = json.optString("html_url", RELEASES_URL)
                val publishedAt = json.optString("published_at", "").substringBefore('T')
                val body = json.optString("body", "")
                val apk = pickApkAsset(json.optJSONArray("assets"))
                val apkVersion = apk?.first?.let(::extractApkVersion)
                val isNewer = when (channel) {
                    UpdateChannel.STABLE -> apkVersion?.let { isNewerVersion(BuildConfig.VERSION_NAME, it) } ?: false
                    UpdateChannel.BETA -> apk != null
                }
                val releaseKey = "${channel.prefKey}:$tagName:$publishedAt:${apk?.first.orEmpty()}:${apk?.third ?: 0L}"
                AndroidUpdateInfo(
                    channel = channel,
                    tagName = tagName,
                    releaseTitle = releaseTitle,
                    isNewer = isNewer,
                    htmlUrl = htmlUrl,
                    publishedAt = publishedAt,
                    body = body,
                    assetName = apk?.first,
                    assetUrl = apk?.second,
                    assetSize = apk?.third ?: 0L,
                    apkVersion = apkVersion,
                    releaseKey = releaseKey,
                )
            }
        }

    suspend fun downloadApk(
        context: Context,
        url: String,
        fileName: String,
        totalHint: Long,
        onProgress: (downloadedBytes: Long, totalBytes: Long) -> Unit,
    ): File = withContext(Dispatchers.IO) {
        val safeName = fileName.replace(Regex("""[^A-Za-z0-9._-]"""), "_").let {
            if (it.endsWith(".apk", ignoreCase = true)) it else "$it.apk"
        }
        val updatesDir = File(context.cacheDir, "updates").apply { mkdirs() }
        updatesDir.listFiles()?.forEach { file ->
            if (file.isFile && (file.name.endsWith(".apk", ignoreCase = true) || file.name.endsWith(".part", ignoreCase = true))) {
                runCatching { file.delete() }
            }
        }

        val partFile = File(updatesDir, "$safeName.part")
        val targetFile = File(updatesDir, safeName)

        val req = Request.Builder()
            .url(url)
            .header("User-Agent", "yt-rust-android/${BuildConfig.VERSION_NAME}")
            .build()

        downloadClient.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw IllegalStateException("Download returned HTTP ${resp.code}")
            }
            val body = resp.body ?: throw IllegalStateException("Empty download response")
            val total = body.contentLength().takeIf { it > 0L } ?: totalHint.coerceAtLeast(0L)
            var downloaded = 0L
            var lastReported = 0L
            onProgress(0L, total)

            body.byteStream().use { input ->
                FileOutputStream(partFile).use { output ->
                    val buffer = ByteArray(16 * 1024)
                    while (true) {
                        val read = input.read(buffer)
                        if (read == -1) break
                        output.write(buffer, 0, read)
                        downloaded += read
                        if (downloaded - lastReported >= 64 * 1024 || (total > 0L && downloaded >= total)) {
                            lastReported = downloaded
                            onProgress(downloaded, total)
                        }
                    }
                    output.flush()
                }
            }
            onProgress(downloaded, maxOf(total, downloaded))
        }

        if (targetFile.exists()) targetFile.delete()
        if (!partFile.renameTo(targetFile)) {
            partFile.copyTo(targetFile, overwrite = true)
            partFile.delete()
        }
        targetFile
    }

    fun installApk(
        context: Context,
        apkFile: File,
        originatingUrl: String? = null,
    ): InstallApkResult {
        if (!apkFile.exists()) return InstallApkResult.FAILED
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && !context.packageManager.canRequestPackageInstalls()) {
            return runCatching {
                val permIntent = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES).apply {
                    data = Uri.parse("package:${context.packageName}")
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                context.startActivity(permIntent)
                InstallApkResult.PERMISSION_REQUESTED
            }.getOrDefault(InstallApkResult.FAILED)
        }
        return runCatching {
            val uri = FileProvider.getUriForFile(
                context,
                "${context.packageName}.fileprovider",
                apkFile,
            )
            val installIntent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                if (!originatingUrl.isNullOrBlank()) {
                    val parsed = Uri.parse(originatingUrl)
                    putExtra(Intent.EXTRA_ORIGINATING_URI, parsed)
                    putExtra(Intent.EXTRA_REFERRER, parsed)
                }
            }
            context.startActivity(installIntent)
            InstallApkResult.LAUNCHED
        }.getOrDefault(InstallApkResult.FAILED)
    }

    fun dialogTitle(info: AndroidUpdateInfo): String {
        val ver = info.apkVersion?.trim()?.trimStart('v', 'V')?.takeIf { it.isNotBlank() }
        return when {
            ver != null -> "Update Available (v$ver)"
            info.channel == UpdateChannel.BETA -> "Beta Update Available"
            else -> "Update Available"
        }
    }

    fun displayTitle(info: AndroidUpdateInfo): String {
        val ver = info.apkVersion?.trim()?.trimStart('v', 'V')?.takeIf { it.isNotBlank() }
        return if (info.channel == UpdateChannel.STABLE && ver != null) {
            "Android v$ver"
        } else {
            info.releaseTitle
        }
    }

    fun formatReleaseNotesForAndroid(
        rawBody: String,
        maxLines: Int = 8,
        maxChars: Int = 420,
    ): String {
        if (rawBody.isBlank()) return ""
        val afterQuickStart = if (rawBody.contains("### Quick Start", ignoreCase = true)) {
            val sepIdx = rawBody.indexOf("\n---")
            if (sepIdx >= 0) rawBody.substring(sepIdx + 4) else rawBody
        } else {
            rawBody
        }
        val cleanedLines = afterQuickStart
            .lineSequence()
            .map { it.trim() }
            .filter { line ->
                line.isNotEmpty() &&
                    !line.startsWith("- **Windows", ignoreCase = true) &&
                    !line.startsWith("- **macOS", ignoreCase = true) &&
                    !line.startsWith("- **Linux", ignoreCase = true) &&
                    !line.startsWith("### Quick Start", ignoreCase = true) &&
                    line != "---"
            }
            .map { line ->
                line.replace(Regex("""^#{1,4}\s+"""), "")
                    .replace("**", "")
                    .replace("`", "")
            }
            .take(maxLines)
            .toList()
        return cleanedLines.joinToString("\n").take(maxChars).trim()
    }

    fun openUrl(context: Context, url: String) {
        runCatching {
            val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            context.startActivity(intent)
        }
    }

    fun formatBytes(bytes: Long): String {
        if (bytes <= 0L) return "0 B"
        val kb = bytes / 1024.0
        val mb = kb / 1024.0
        return when {
            mb >= 1.0 -> String.format(Locale.US, "%.1f MB", mb)
            kb >= 1.0 -> String.format(Locale.US, "%.0f KB", kb)
            else -> "$bytes B"
        }
    }
}
