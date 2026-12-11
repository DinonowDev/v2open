package app.v2open.core

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager

/** The Mac's `AppIconStore`: `app_icon` picks one of the launcher aliases in the manifest. */
object AppIcon {
    /** Setting value → locale key, the Mac's order. */
    val options = listOf("default" to "iconDefault", "lime" to "iconLime", "violet" to "iconViolet")

    fun alias(name: String): String = when (name) {
        "lime" -> "LauncherLime"
        "violet" -> "LauncherViolet"
        else -> "LauncherDefault"
    }

    /** The option whose launcher alias is enabled now. */
    fun current(context: Context): String {
        val pm = context.packageManager
        return options.map { it.first }.firstOrNull { name ->
            val state = pm.getComponentEnabledSetting(ComponentName(context.packageName, "${context.packageName}.${alias(name)}"))
            // DEFAULT means the manifest value: only LauncherDefault is enabled there.
            state == PackageManager.COMPONENT_ENABLED_STATE_ENABLED ||
                (state == PackageManager.COMPONENT_ENABLED_STATE_DEFAULT && name == "default")
        } ?: "default"
    }

    /** Enables the chosen alias and disables the others. The launcher may take a moment to redraw. */
    fun apply(context: Context, name: String) {
        val pm = context.packageManager
        val chosen = alias(name)
        // Enable first so there is never a moment with no launcher entry.
        val ordered = options.map { alias(it.first) }.distinct().sortedBy { if (it == chosen) 0 else 1 }
        for (alias in ordered) {
            val component = ComponentName(context.packageName, "${context.packageName}.$alias")
            val state = if (alias == chosen) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DISABLED
            if (pm.getComponentEnabledSetting(component) == state) continue
            runCatching { pm.setComponentEnabledSetting(component, state, PackageManager.DONT_KILL_APP) }
        }
    }
}
