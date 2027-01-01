package com.ytrust.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class AndroidUpdaterDisplayTest {
    private fun info(
        channel: UpdateChannel = UpdateChannel.STABLE,
        tagName: String = "v0.3.9",
        releaseTitle: String = "Release v0.3.9",
        apkVersion: String? = "0.1.1",
    ) = AndroidUpdateInfo(
        channel = channel,
        tagName = tagName,
        releaseTitle = releaseTitle,
        isNewer = true,
        htmlUrl = "https://github.com/Genesfi/yt-rust/releases/tag/$tagName",
        publishedAt = "2026-12-29",
        body = "",
        assetName = "yt-rust-android-0.1.1.apk",
        assetUrl = "https://example.com/app.apk",
        assetSize = 15_300_000L,
        apkVersion = apkVersion,
        releaseKey = "stable:$tagName",
    )

    @Test
    fun stableUpdateShowsAndroidVersionWithoutDesktopReleaseTag() {
        val update = info(tagName = "v0.3.9", apkVersion = "0.1.1")
        val dialog = AndroidUpdater.dialogTitle(update)
        val display = AndroidUpdater.displayTitle(update)

        assertEquals("Update Available (v0.1.1)", dialog)
        assertEquals("Android v0.1.1", display)
        assertFalse(dialog.contains("0.3.9"))
        assertFalse(display.contains("0.3.9"))
    }

    @Test
    fun stableUpdateWithoutApkVersionFallsBackCleanlyWithoutDesktopTag() {
        val update = info(tagName = "v0.3.9", apkVersion = null)
        assertEquals("Update Available", AndroidUpdater.dialogTitle(update))
    }

    @Test
    fun betaUpdateHandlesVersionAndReleaseTitle() {
        val withVer = info(
            channel = UpdateChannel.BETA,
            tagName = "beta",
            releaseTitle = "Beta (Rolling)",
            apkVersion = "v0.1.2-beta.1",
        )
        assertEquals("Update Available (v0.1.2-beta.1)", AndroidUpdater.dialogTitle(withVer))
        assertEquals("Beta (Rolling)", AndroidUpdater.displayTitle(withVer))

        val withoutVer = withVer.copy(apkVersion = null)
        assertEquals("Beta Update Available", AndroidUpdater.dialogTitle(withoutVer))
    }
}
