package com.ytrust.android

import android.app.Application
import com.ytrust.android.data.YtRepository

class YtRustApp : Application() {
    lateinit var repository: YtRepository
        private set

    override fun onCreate() {
        super.onCreate()
        repository = YtRepository(this)
    }
}
