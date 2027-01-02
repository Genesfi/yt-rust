package com.ytrust.android

import android.Manifest
import android.app.PendingIntent
import android.app.PictureInPictureParams
import android.app.RemoteAction
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Rect
import android.graphics.drawable.Icon
import android.os.Build
import android.os.Bundle
import android.util.Rational
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.lifecycleScope
import com.ytrust.android.player.YtPlayerController
import com.ytrust.android.ui.DeepLinkParser
import com.ytrust.android.ui.DeepLinkTarget
import com.ytrust.android.ui.YtRustRoot
import com.ytrust.android.ui.theme.YtRustTheme
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private lateinit var playerController: YtPlayerController

    private val isInPipModeState = MutableStateFlow(false)
    private val pendingDeepLinkState = MutableStateFlow<DeepLinkTarget?>(null)
    private var pipSourceRect: Rect? = null

    private val notifPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { /* Best effort for media playback controls */ }

    private val pipReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action != ACTION_PIP_CONTROL) return
            when (intent.getStringExtra(EXTRA_PIP_COMMAND)) {
                CMD_PREV -> playerController.playPreviousInQueue()
                CMD_TOGGLE -> playerController.togglePlayPause()
                CMD_NEXT -> playerController.playNextInQueue()
                CMD_BG_AUDIO -> switchPipToBackgroundAudio()
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val app = application as YtRustApp
        val repository = app.repository
        playerController = app.playerController

        pendingDeepLinkState.value = DeepLinkParser.parseIntent(intent)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED
            ) {
                notifPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }

        val filter = IntentFilter(ACTION_PIP_CONTROL)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(pipReceiver, filter, RECEIVER_NOT_EXPORTED)
        } else {
            @Suppress("UnspecifiedRegisterReceiverFlag")
            registerReceiver(pipReceiver, filter)
        }

        lifecycleScope.launch {
            playerController.state
                .map { st ->
                    listOf(
                        st.isPlaying,
                        st.isExpanded,
                        st.audioOnlyMode,
                        st.activeVideo?.id,
                    )
                }
                .distinctUntilChanged()
                .collect {
                    val isPlaying = playerController.state.value.isPlaying
                    updatePictureInPictureParams(
                        isPlaying = isPlaying,
                        autoEnter = playerController.shouldEnterPip(requireExpanded = true),
                    )
                }
        }

        setContent {
            var themeMode by remember { mutableStateOf(repository.getThemeMode()) }
            var accentPreset by remember { mutableStateOf(repository.getAccentPreset()) }
            val systemDark = isSystemInDarkTheme()
            val darkTheme = com.ytrust.android.ui.theme.isDarkThemeMode(themeMode, systemDark)
            val oledTheme = themeMode == "oled"
            val isInPipMode by isInPipModeState.collectAsState()
            val pendingDeepLink by pendingDeepLinkState.collectAsState()

            LaunchedEffect(darkTheme) {
                enableEdgeToEdge(
                    statusBarStyle = if (darkTheme) {
                        SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
                    } else {
                        SystemBarStyle.light(
                            android.graphics.Color.TRANSPARENT,
                            android.graphics.Color.TRANSPARENT,
                        )
                    },
                    navigationBarStyle = if (darkTheme) {
                        SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
                    } else {
                        SystemBarStyle.light(
                            android.graphics.Color.TRANSPARENT,
                            android.graphics.Color.TRANSPARENT,
                        )
                    },
                )
            }

            YtRustTheme(
                darkTheme = darkTheme,
                oledTheme = oledTheme,
                accentKey = accentPreset,
            ) {
                YtRustRoot(
                    repository = repository,
                    playerController = playerController,
                    themeMode = themeMode,
                    onThemeModeChange = { themeMode = it },
                    accentPreset = accentPreset,
                    onAccentPresetChange = { accentPreset = it },
                    onFullscreenChanged = { fullscreen ->
                        applyFullscreenSystemUi(fullscreen)
                    },
                    isInPipMode = isInPipMode,
                    onEnterPipRequested = { enterPipIfPossible() },
                    onVideoBoundsChanged = { rect ->
                        pipSourceRect = rect
                        if (!isInPipModeState.value) {
                            updatePictureInPictureParams(
                                isPlaying = playerController.state.value.isPlaying,
                                autoEnter = playerController.shouldEnterPip(requireExpanded = true),
                            )
                        }
                    },
                    pendingDeepLink = pendingDeepLink,
                    onDeepLinkConsumed = { pendingDeepLinkState.value = null },
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        DeepLinkParser.parseIntent(intent)?.let { target ->
            pendingDeepLinkState.value = target
        }
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S && playerController.shouldEnterPip(requireExpanded = true)) {
            enterPipIfPossible()
        }
    }

    override fun onPictureInPictureModeChanged(
        isInPictureInPictureMode: Boolean,
        newConfig: Configuration,
    ) {
        super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
        if (isInPictureInPictureMode &&
            playerController.state.value.activeVideo != null &&
            !playerController.state.value.isExpanded
        ) {
            playerController.expand()
        }
        isInPipModeState.value = isInPictureInPictureMode
        val inFg = isInPictureInPictureMode || !playerController.isBackgroundFromPip()
        playerController.onAppForegroundState(inForeground = inFg, isPipMode = isInPictureInPictureMode)
        updatePictureInPictureParams(
            isPlaying = playerController.state.value.isPlaying,
            autoEnter = playerController.shouldEnterPip(requireExpanded = true) && !isInPictureInPictureMode,
        )
    }

    private fun enterPipIfPossible() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            playerController.shouldEnterPip(requireExpanded = false)
        ) {
            if (!playerController.state.value.isExpanded) {
                playerController.expand()
            }
            enterPictureInPictureMode(
                buildPipParams(
                    isPlaying = playerController.state.value.isPlaying,
                    autoEnter = playerController.shouldEnterPip(requireExpanded = true),
                ),
            )
        }
    }

    private fun updatePictureInPictureParams(isPlaying: Boolean, autoEnter: Boolean) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            runCatching {
                setPictureInPictureParams(buildPipParams(isPlaying, autoEnter))
            }
        }
    }

    private fun switchPipToBackgroundAudio() {
        if (playerController.state.value.activeVideo == null) return
        playerController.continueInBackgroundAudioFromPip()
        if (isInPictureInPictureMode) {
            moveTaskToBack(true)
        }
    }

    private fun buildPipParams(isPlaying: Boolean, autoEnter: Boolean): PictureInPictureParams {
        val (w, h) = playerController.pipAspectRatio()
        val prevAction = pipRemoteAction(
            iconRes = android.R.drawable.ic_media_previous,
            title = "Previous",
            command = CMD_PREV,
            requestCode = 1,
        )
        val toggleAction = pipRemoteAction(
            iconRes = if (isPlaying) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play,
            title = if (isPlaying) "Pause" else "Play",
            command = CMD_TOGGLE,
            requestCode = 2,
        )
        val nextAction = pipRemoteAction(
            iconRes = android.R.drawable.ic_media_next,
            title = "Next",
            command = CMD_NEXT,
            requestCode = 3,
        )
        val bgAudioAction = pipRemoteAction(
            iconRes = R.drawable.ic_pip_headphones,
            title = "Background audio",
            command = CMD_BG_AUDIO,
            requestCode = 4,
        )
        val actions = if (maxNumPictureInPictureActions >= 4) {
            listOf(prevAction, toggleAction, nextAction, bgAudioAction)
        } else {
            listOf(bgAudioAction, toggleAction, nextAction)
        }
        val builder = PictureInPictureParams.Builder()
            .setAspectRatio(Rational(w, h))
            .setActions(actions)
        pipSourceRect?.takeIf { !it.isEmpty && autoEnter }?.let { rect ->
            builder.setSourceRectHint(rect)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            builder.setAutoEnterEnabled(autoEnter)
            builder.setSeamlessResizeEnabled(true)
        }
        return builder.build()
    }

    private fun pipRemoteAction(
        iconRes: Int,
        title: String,
        command: String,
        requestCode: Int,
    ): RemoteAction {
        val intent = Intent(ACTION_PIP_CONTROL)
            .setPackage(packageName)
            .putExtra(EXTRA_PIP_COMMAND, command)
        val pending = PendingIntent.getBroadcast(
            this,
            requestCode,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return RemoteAction(Icon.createWithResource(this, iconRes), title, title, pending)
    }

    private fun applyFullscreenSystemUi(fullscreen: Boolean) {
        val controller = WindowCompat.getInsetsController(window, window.decorView)
        if (fullscreen) {
            requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            controller.systemBarsBehavior =
                WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            controller.hide(WindowInsetsCompat.Type.systemBars())
        } else {
            requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            controller.show(WindowInsetsCompat.Type.systemBars())
        }
    }

    override fun onStart() {
        super.onStart()
        if (!isInPictureInPictureMode) {
            playerController.clearBackgroundFromPip()
        }
        playerController.onAppForegroundState(inForeground = true, isPipMode = isInPictureInPictureMode)
    }

    override fun onStop() {
        super.onStop()
        val keepAlive = playerController.shouldKeepBackgroundAlive()
        playerController.onAppForegroundState(inForeground = false, isPipMode = isInPictureInPictureMode)
        if (!isChangingConfigurations && !isInPictureInPictureMode && !keepAlive) {
            playerController.exoPlayer.pause()
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        runCatching { unregisterReceiver(pipReceiver) }
        if (isFinishing && (!playerController.shouldKeepBackgroundAlive() || !playerController.exoPlayer.isPlaying)) {
            playerController.closePlayer()
            val repo = (application as YtRustApp).repository
            repo.tvJscSolver.release()
            repo.poTokenMinter.release()
        }
    }

    companion object {
        private const val ACTION_PIP_CONTROL = "com.ytrust.android.PIP_CONTROL"
        private const val EXTRA_PIP_COMMAND = "cmd"
        private const val CMD_PREV = "prev"
        private const val CMD_TOGGLE = "toggle"
        private const val CMD_NEXT = "next"
        private const val CMD_BG_AUDIO = "bg_audio"
    }
}
