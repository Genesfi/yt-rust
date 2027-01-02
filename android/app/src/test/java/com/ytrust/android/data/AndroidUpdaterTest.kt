package com.ytrust.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class AndroidUpdaterTest {
    private fun candidate(
        tagName: String,
        apkVersion: String? = null,
        assetName: String? = apkVersion?.let { "yt-rust-android-$it.apk" },
        draft: Boolean = false,
        prerelease: Boolean = false,
        publishedAt: String = "2027-01-02",
    ) = AndroidReleaseCandidate(
        tagName = tagName,
        releaseTitle = "Release $tagName",
        htmlUrl = "https://github.com/Genesfi/yt-rust/releases/tag/$tagName",
        publishedAt = publishedAt,
        body = "",
        draft = draft,
        prerelease = prerelease,
        assetName = assetName,
        assetUrl = assetName?.let { "https://example.com/$it" },
        assetSize = if (assetName != null) 15_000_000L else 0L,
        apkVersion = apkVersion,
    )

    @Test
    fun selectsAndroidOnlyReleaseWhenDesktopOnlyReleaseIsNewer() {
        val candidates = listOf(
            candidate(tagName = "v0.4.1", apkVersion = null, assetName = null),
            candidate(tagName = "android-v0.1.3", apkVersion = "0.1.3"),
            candidate(tagName = "v0.4.0", apkVersion = "0.1.2"),
        )

        val picked = AndroidUpdater.selectBestStableAndroidRelease(candidates)
        assertEquals("android-v0.1.3", picked?.tagName)
        assertEquals("0.1.3", picked?.apkVersion)
    }

    @Test
    fun skipsDraftPrereleaseAndBetaReleases() {
        val candidates = listOf(
            candidate(tagName = "android-v0.1.5", apkVersion = "0.1.5", draft = true),
            candidate(tagName = "android-v0.1.4", apkVersion = "0.1.4", prerelease = true),
            candidate(tagName = "beta", apkVersion = "0.1.9"),
            candidate(tagName = "android-v0.1.3", apkVersion = "0.1.3"),
        )

        val picked = AndroidUpdater.selectBestStableAndroidRelease(candidates)
        assertEquals("android-v0.1.3", picked?.tagName)
    }

    @Test
    fun prefersHighestApkSemverAcrossCombinedAndAndroidOnlyReleases() {
        val candidates = listOf(
            candidate(tagName = "v0.4.1", apkVersion = "0.1.2"),
            candidate(tagName = "android-v0.1.4", apkVersion = "0.1.4"),
            candidate(tagName = "android-v0.1.3", apkVersion = "0.1.3"),
        )

        val picked = AndroidUpdater.selectBestStableAndroidRelease(candidates)
        assertEquals("android-v0.1.4", picked?.tagName)
    }

    @Test
    fun returnsNullWhenNoStableApkReleaseExists() {
        val candidates = listOf(
            candidate(tagName = "v0.4.1", apkVersion = null, assetName = null),
            candidate(tagName = "beta", apkVersion = "0.1.3-beta.1", prerelease = true),
        )

        assertNull(AndroidUpdater.selectBestStableAndroidRelease(candidates))
    }

    @Test
    fun prefersVersionedApkOverUnversionedApk() {
        val candidates = listOf(
            candidate(tagName = "v0.4.1", apkVersion = null, assetName = "app-release.apk"),
            candidate(tagName = "android-v0.1.3", apkVersion = "0.1.3"),
        )

        val picked = AndroidUpdater.selectBestStableAndroidRelease(candidates)
        assertEquals("android-v0.1.3", picked?.tagName)
    }
}
