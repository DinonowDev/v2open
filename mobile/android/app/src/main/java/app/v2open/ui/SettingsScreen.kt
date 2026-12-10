package app.v2open.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import app.v2open.core.Locales
import app.v2open.core.Model

@Composable
fun SettingsScreen(model: Model) {
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState())
            .padding(horizontal = PageLayout.horizontal)
            .padding(bottom = PageLayout.bottom + PageLayout.tabBarClearance),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        PageHeader(model.t("settings"))
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            SettingsSectionLabel(model.t("general"))
            SettingsCard {
                SettingsSelectRow(model.t("language"), Icons.Filled.Language, model.language, Locales.options) { model.set("language", it) }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("theme"), Icons.Filled.Contrast, model.settings.optString("theme", "dark"),
                    listOf("dark" to model.t("themeDark"), "light" to model.t("themeLight"), "system" to model.t("themeSystem")),
                ) { model.set("theme", it) }
                SettingsDivider()
                SettingsSelectRow(
                    model.t("connectButtonSize"), Icons.Filled.RadioButtonUnchecked, model.settings.optString("connect_button_size", "medium"),
                    listOf("small" to model.t("sizeSmall"), "medium" to model.t("sizeMedium"), "large" to model.t("sizeLarge")),
                ) { model.set("connect_button_size", it) }
            }
        }
    }
}
