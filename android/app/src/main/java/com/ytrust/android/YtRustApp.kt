package com.ytrust.android

import android.app.Application
import com.ytrust.android.data.YtRepository
import com.ytrust.android.player.YtPlayerController

class YtRustApp : Application() {
    lateinit var repository: YtRepository
        private set

    val playerController: YtPlayerController by lazy {
        YtPlayerController(this, repository)
    }

    override fun onCreate() {
        super.onCreate()
        repository = YtRepository(this)
    }
}
