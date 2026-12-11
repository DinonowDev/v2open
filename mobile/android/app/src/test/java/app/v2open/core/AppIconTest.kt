package app.v2open.core

import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class AppIconTest {
    @Test
    fun optionsMatchTheMacIcons() {
        // Same values and order as the Mac's AppIconStore, and every one has a PNG in Resources/AppIcons.
        assertEquals(listOf("default", "lime", "violet"), AppIcon.options.map { it.first })
        assertEquals(listOf("iconDefault", "iconLime", "iconViolet"), AppIcon.options.map { it.second })
        val icons = generateSequence(File("").absoluteFile) { it.parentFile }
            .map { File(it, "macos-app/Resources/AppIcons") }.first { it.isDirectory }
        for ((name, _) in AppIcon.options) assert(File(icons, "$name.png").isFile) { "missing $name.png" }
    }

    @Test
    fun eachOptionHasItsOwnLauncherAlias() {
        assertEquals("LauncherDefault", AppIcon.alias("default"))
        assertEquals("LauncherLime", AppIcon.alias("lime"))
        assertEquals("LauncherViolet", AppIcon.alias("violet"))
        // Unknown values (a setting from a newer Mac build) fall back to the default icon.
        assertEquals("LauncherDefault", AppIcon.alias("ocean"))
        assertEquals(3, AppIcon.options.map { AppIcon.alias(it.first) }.toSet().size)
        // Every alias is declared in the manifest.
        val manifest = generateSequence(File("").absoluteFile) { it.parentFile }
            .map { File(it, "mobile/android/app/src/main/AndroidManifest.xml") }.first { it.isFile }.readText()
        for ((name, _) in AppIcon.options) assert(manifest.contains("android:name=\".${AppIcon.alias(name)}\"")) { name }
    }
}
