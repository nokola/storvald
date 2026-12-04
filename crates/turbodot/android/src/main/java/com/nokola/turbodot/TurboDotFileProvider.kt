package com.nokola.turbodot

import androidx.core.content.FileProvider

/**
 * The library's own FileProvider class, so its manifest <provider> entry can
 * never collide with another library that also declares
 * androidx.core.content.FileProvider.
 */
class TurboDotFileProvider : FileProvider()
