package app.v2open.ui

import org.junit.Assert.assertEquals
import org.junit.Test

class AppPickerTest {
    private fun app(label: String, pkg: String, system: Boolean = false) = PhoneApp(label, pkg, null, system)

    private val catalog = listOf(
        app("Android System WebView", "com.google.android.webview", system = true),
        app("Bamboo Trader", "net.bambootrader.app"),
        app("Chrome", "com.android.chrome"),
        app("isurface_app", "com.isurface.isurface_app"),
    )

    private fun names(list: List<PhoneApp>) = list.map { it.label }

    @Test fun pickedWhenOpenedComeFirst() {
        assertEquals(
            listOf("Chrome", "Bamboo Trader", "isurface_app"),
            names(pickerApps(catalog, setOf("com.android.chrome"), "", showSystem = false)),
        )
    }

    // The bug: picking the first app re-sorted the list, so the next tap hit the row that moved under it.
    @Test fun orderDependsOnlyOnThePicksWhenTheSheetOpened() {
        val opened = pickerApps(catalog, emptySet(), "", showSystem = true)
        assertEquals(listOf("Android System WebView", "Bamboo Trader", "Chrome", "isurface_app"), names(opened))
        // Whatever is tapped afterwards, the sheet keeps calling pickerApps with the same openPicks.
        assertEquals(opened, pickerApps(catalog, emptySet(), "", showSystem = true))
    }

    @Test fun systemAppsHiddenUnlessShownOrPickedAtOpen() {
        assertEquals(
            listOf("Bamboo Trader", "Chrome", "isurface_app"),
            names(pickerApps(catalog, emptySet(), "", showSystem = false)),
        )
        // A system app picked before the sheet opened stays listed, so unpicking it does not make it vanish.
        assertEquals(
            listOf("Android System WebView", "Bamboo Trader", "Chrome", "isurface_app"),
            names(pickerApps(catalog, setOf("com.google.android.webview"), "", showSystem = false)),
        )
    }

    @Test fun searchMatchesLabelOrPackage() {
        assertEquals(listOf("Chrome"), names(pickerApps(catalog, emptySet(), " chrom ", showSystem = false)))
        assertEquals(listOf("Bamboo Trader"), names(pickerApps(catalog, emptySet(), "bambootrader", showSystem = false)))
    }
}
