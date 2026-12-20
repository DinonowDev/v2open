package app.v2open.core

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import android.content.Intent
import android.net.VpnService
import app.v2open.vpn.BoxVpnService
import app.v2open.vpn.AutoUpdate
import app.v2open.vpn.Alerts
import app.v2open.vpn.OnDemand
import app.v2open.vpn.Tunnel
import app.v2open.vpn.UpdateCheck
import app.v2open.vpn.V2Widget
import app.v2open.vpn.VpnState
import app.v2open.vpn.switchOnSelect
import app.v2open.vpn.VpnStatus
import kotlinx.coroutines.Job
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Restore
import androidx.compose.material.icons.filled.Link
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.nio.ByteBuffer
import java.nio.charset.CodingErrorAction

enum class ToastTone { Success, Warning, Error, Info }
data class Toast(val id: Long, val text: String, val tone: ToastTone, val actionLabel: String? = null, val action: (() -> Unit)? = null)

/** Bottom sheets of the Configs page (the Mac app's overlays). */
sealed interface Sheet {
    data object Add : Sheet
    data object Scan : Sheet
    data class ProfileMenu(val profile: JSONObject) : Sheet
    data class GroupShare(val groupId: String, val share: JSONObject) : Sheet
    data class Qr(val title: String, val link: String) : Sheet
    /** `ProfileShareSheet`'s lock section: the profile as a `.v2box` with password, note, allowed IDs and expiry. */
    data class LockShare(val profile: JSONObject) : Sheet
    /** One text field: "rename" / "group_url" (target = group) or "password" (payload = locked import). */
    data class Input(val kind: String, val initial: String = "", val target: JSONObject? = null, val payload: ImportPayload? = null) : Sheet
    /** `CreatorNoteSheet`: the message a shared library carries for whoever imports it. */
    data class Note(val text: String) : Sheet
    /** [confirm] labels the red button; null means "Delete". [icon] defaults to the trash can. */
    data class Confirm(
        val title: String,
        val message: String,
        val confirm: String? = null,
        val icon: androidx.compose.ui.graphics.vector.ImageVector? = null,
        val action: () -> Unit,
    ) : Sheet
    /** A sheet a settings page draws itself (route set name, presets, DNS server editor, …). */
    /** Opened on launch when a newer release is out: install, remind me later, or skip this version. */
    data object Update : Sheet
    data class Custom(val key: String, val content: @androidx.compose.runtime.Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) : Sheet
}

/** What `import` receives: text (links, subscription, YAML, NPV text) or a binary file as base64. */
data class ImportPayload(val text: String? = null, val data: String? = null, val fileName: String = "", val locked: Boolean = false, val replace: Boolean = false)

/** What the link-import prompt shows: the first link, shortened, and how many more lines follow. */
internal fun linkPreview(text: String, max: Int = 80): String {
    val lines = text.lines().map { it.trim() }.filter { it.isNotEmpty() }
    val first = lines.firstOrNull().orEmpty()
    val head = if (first.length > max) first.take(max - 1) + "…" else first
    return if (lines.size > 1) "$head (+${lines.size - 1})" else head
}

/** `import` refuses a whole library until the user confirms (native/core `LIBRARY_CONFIRM`). */
const val LIBRARY_CONFIRM = "library import needs confirmation"

/** Android counterpart of `Model.swift`: holds core state and navigation, calls the core off the main thread. */
private const val AUTO_PING_MS = 60_000L
/** Longest a config build (`mobile_config`, best-server pick) may take before Connect gives up. */
internal const val PLAN_TIMEOUT_MS = 60_000L

internal enum class PlanOutcome { Start, StopHelpers, Ignore }

/**
 * What to do with a config build that just finished: start it if it is still the current Connect;
 * after a Cancel (or timeout) stop the helpers it started; leave them when a newer Connect is
 * already building its own (`mobile_config` replaces them).
 */
internal fun planOutcome(connecting: Boolean, gen: Int, currentGen: Int): PlanOutcome = when {
    connecting && gen == currentGen -> PlanOutcome.Start
    connecting -> PlanOutcome.Ignore
    else -> PlanOutcome.StopHelpers
}

/**
 * Every field Compose reads is snapshot state, so screens that get the same Model can be skipped
 * when nothing they read changed (without this the whole page recomposes on every state poll).
 */
@Stable
class Model(private val context: Context) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    private var stateValue by mutableStateOf(JSONObject())
    var state: JSONObject
        get() = stateValue
        private set(value) {
            stateValue = value
            value.optJSONObject("runtime")?.let { runtimeValue = it }
            // The service, tile and widget translate with this (no `state` call from there).
            Tunnel.language = value.optJSONObject("settings")?.optString("language", "en")?.ifEmpty { "en" } ?: "en"
            // Subscription limits, at most once a minute (the Mac checks them on every tick).
            val now = System.currentTimeMillis()
            if (value.has("groups") && now - alertsCheckedAt > 60_000) {
                alertsCheckedAt = now
                scope.launch(Dispatchers.IO) { runCatching { Alerts.subscriptions(context, value) } }
            }
        }
    private var alertsCheckedAt = 0L
    var page by mutableStateOf("home")
    val stack = mutableStateListOf<String>()
    var toast by mutableStateOf<Toast?>(null)
        private set
    /** Configs being pinged now (the Mac's `pingingIds`): their rows spin and their ping buttons wait. */
    val pingingIds = mutableStateListOf<String>()
    val pinging: Boolean get() = pingingIds.isNotEmpty()
    /** Set by the activity: polling only runs while the app is on screen. */
    var foreground by mutableStateOf(true)
    var systemLight by mutableStateOf(false)
    var sheet by mutableStateOf<Sheet?>(null)
    /** True from the tap on Connect until the tunnel is up or has failed. */
    var connecting by mutableStateOf(false)
        private set
    /** Set by the activity: shows Android's VPN consent dialog, then calls [onVpnPermission]. */
    var requestVpnPermission: ((Intent) -> Unit)? = null
    private var pendingSmart: Boolean? = null
    private var pollJob: Job? = null
    /**
     * Bumped by every Connect and every Disconnect: a config that finishes building after the user
     * cancelled (or after a newer Connect) is not started.
     */
    private var connectGen = 0
    /** Gives up on a config build that hangs (best-server ping, WARP sign-up, a helper that never listens). */
    private var planWatch: Job? = null

    val settings: JSONObject get() = state.optJSONObject("settings") ?: JSONObject()
    /**
     * Its own snapshot state, so the poll while connected (speeds and timer every second, see
     * [startPolling]) only recomposes what shows them, not every page that reads [state].
     */
    private var runtimeValue by mutableStateOf(JSONObject())
    val runtime: JSONObject get() = runtimeValue
    /**
     * The VPN service's state, Android's source of truth for the tunnel. The core's
     * `runtime.connected` lags behind it (the service tells the core after sing-box is up, and its
     * `disconnect` after the UI's last refresh), which left Home on Connected after a disconnect.
     */
    var vpnStatus by mutableStateOf<VpnStatus>(VpnState.status.value)
        private set
    // Derived: readers recompose only when the value changes, not on every runtime poll.
    val runtimeConnected: Boolean by derivedStateOf { vpnStatus == VpnStatus.Started }
    /** The connect button's Connecting look: from the tap until the service reports Started or a stop. */
    val showConnecting: Boolean by derivedStateOf { connecting || vpnStatus == VpnStatus.Starting }
    val runtimePhase: String by derivedStateOf { runtimeValue.optString("phase") }
    val runtimeError: String by derivedStateOf { runtimeValue.optString("error") }
    val runtimeConnectedAt: Long by derivedStateOf { runtimeValue.optLong("connected_at") }
    val groups: List<JSONObject> get() = state.optJSONArray("groups").objects()
    // Derived so readers (Root, every page) only recompose when the value changes, not on every
    // state poll (once a second while connected).
    val language: String by derivedStateOf { settings.optString("language", "en").ifEmpty { "en" } }
    val rtl: Boolean by derivedStateOf { language == "fa" || language == "ar" }
    val themeLight: Boolean by derivedStateOf {
        when (settings.optString("theme", "dark")) {
            "light" -> true
            "system" -> systemLight
            else -> false
        }
    }
    val current: String get() = stack.lastOrNull() ?: page

    fun boot() {
        scope.launch {
            // Opening the core (library parse, first-launch geo copy) and the first locale table
            // load used to run on the main thread during the cold start.
            // A core that fails to open (full disk, broken library) shows an error instead of
            // crashing the app at launch.
            val opened = withContext(Dispatchers.IO) {
                // QR images and other shared files (full credentials) from the last run.
                runCatching { File(context.cacheDir, "share").deleteRecursively() }
                runCatching { Tunnel.ensureCore(context) }
            }
            coreReady.complete(Unit)
            opened.exceptionOrNull()?.let { showToast(it.message ?: t("failed"), ToastTone.Error) }
            io { V2Core.rpc("state") }.optJSONObject("data")?.let { state = it }
            io { Locales.warm(context, language) }
            // Every config is pinged as soon as the app opens (the first round used to run before
            // the configs were loaded, so nothing was pinged until a minute later).
            startAutoPing()
            io { AutoUpdate.sync(context, settings) }
            io { OnDemand.sync(context, settings) }
            refreshSubscriptionsOnLaunch()
            updateDismissed = updatePrefs.getString("dismissed", "").orEmpty()
            io { UpdateCheck.sync(context, settings) }
            // Right after launch (a moment for the first screen), like the Mac.
            if (settings.optBoolean("app_update_check", true)) { delay(1_500); checkForUpdates(interactive = false) }
        }
        scope.launch { VpnState.status.collect(::onVpnStatus) }
    }

    // ---- App update (Mac `AppUpdater`): GitHub's latest release, checked at launch and from About ----
    var updateRelease by mutableStateOf<AppUpdate.Release?>(null)
    var updateChecking by mutableStateOf(false)
    /** `upToDate`, or a failure message, under the About buttons. */
    var updateStatus by mutableStateOf("")
    private val updatePrefs get() = context.getSharedPreferences("update", Context.MODE_PRIVATE)
    var updateDismissed by mutableStateOf("")
        private set
    /** "Remind me later": the prompt and the banner stay hidden until the app is started again. */
    var updateSnoozed by mutableStateOf(false)
        private set

    /** Debug builds skip the automatic check, like the Mac's V2Open-Dev. */
    private val devBuild: Boolean get() = context.applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE != 0

    fun currentVersion(): AppUpdate.Version {
        val pkg = context.packageManager.getPackageInfo(context.packageName, 0)
        val build = if (android.os.Build.VERSION.SDK_INT >= 28) pkg.longVersionCode.toInt() else @Suppress("DEPRECATION") pkg.versionCode
        return AppUpdate.parse(pkg.versionName ?: "0.0.0", build)
    }

    fun checkForUpdates(interactive: Boolean) {
        if (updateChecking) return
        if (!interactive && devBuild) return
        updateChecking = true
        updateStatus = ""
        scope.launch {
            val found = io { runCatching { AppUpdate.fetchLatest() } }
            val current = io { currentVersion() }
            updateChecking = false
            found.onSuccess { release ->
                if (release.version.isNewer(current)) {
                    updateRelease = release
                    updateStatus = ""
                    if (updateDismissed != release.version.display) UpdateCheck.notifyOnce(context, release)
                    // Never over a sheet the user is working in; the Home banner still shows it.
                    if (!interactive && sheet == null && AppUpdate.shouldPrompt(release.version, current, updateDismissed, updateSnoozed)) {
                        sheet = Sheet.Update
                    }
                } else {
                    updateRelease = null
                    updateStatus = t("upToDate")
                    if (interactive) showToast(t("upToDate"), ToastTone.Success)
                }
            }.onFailure {
                updateStatus = "${t("updateFailed")}: ${it.message ?: it}"
                if (interactive) showToast(t("updateFailed"), ToastTone.Error)
            }
        }
    }

    /** "Skip this version": no prompt or banner until a newer release than this one. */
    fun dismissUpdate() {
        if (sheet == Sheet.Update) sheet = null
        val release = updateRelease ?: return
        updateDismissed = release.version.display
        updatePrefs.edit().putString("dismissed", updateDismissed).apply()
    }

    /** Back or a tap outside: closes the open sheet; for the update prompt that means "Remind me later". */
    fun closeSheet() {
        if (sheet == Sheet.Update) remindUpdateLater() else sheet = null
    }

    /** "Remind me later" (also the banner's "Not now"): hidden until the next start of the app. */
    fun remindUpdateLater() {
        if (sheet == Sheet.Update) sheet = null
        updateSnoozed = true
    }

    /** Download progress 0…1 while "Download and install" runs, else null. */
    var updateProgress by mutableStateOf<Float?>(null)
        private set
    /** Last download/verify failure, shown in the banner. */
    var updateError by mutableStateOf("")
        private set

    /** Opens the release page in the browser. */
    fun openReleasePage() {
        val url = updateRelease?.page?.ifEmpty { null } ?: "https://github.com/${AppUpdate.REPO}/releases/latest"
        runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    }

    /**
     * The Mac's "Download and Install": fetches the APK inside the app, checks GitHub's SHA-256 and the
     * signing certificate, then opens the system installer (Android always asks the user to confirm).
     * The first time, Android sends the user to "Install unknown apps" for V2Open; tapping again installs.
     */
    fun installUpdate() {
        val release = updateRelease ?: return
        val url = release.apk ?: return openReleasePage()
        if (updateProgress != null) return
        if (!context.packageManager.canRequestPackageInstalls()) {
            showToast(t("updateAllowInstall"), ToastTone.Info)
            runCatching {
                context.startActivity(
                    Intent(android.provider.Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}"))
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
            }
            return
        }
        updateError = ""
        updateProgress = 0f
        scope.launch {
            val apk = java.io.File(context.cacheDir, "update/V2Open-${release.version.major}.${release.version.minor}.${release.version.patch}-${release.version.build}.apk")
            val result = io {
                runCatching {
                    apk.parentFile?.listFiles()?.filter { it != apk }?.forEach { it.delete() }
                    AppUpdate.download(url, apk) { value -> scope.launch { updateProgress = value } }
                    val want = release.sha256
                    if (want != null && AppUpdate.sha256(apk) != want) { apk.delete(); error(t("updateChecksum")) }
                    if (!AppUpdate.sameSigner(context, apk)) { apk.delete(); error(t("updateSignatureAndroid")) }
                }
            }
            updateProgress = null
            result.onSuccess {
                val uri = androidx.core.content.FileProvider.getUriForFile(context, "${context.packageName}.files", apk)
                runCatching {
                    context.startActivity(
                        Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive")
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK),
                    )
                }.onFailure { updateError = it.message ?: "$it" }
            }.onFailure {
                updateError = it.message ?: "$it"
                android.util.Log.w("V2Open", "update: $updateError")
            }
        }
    }

    /** As the Mac `refreshSubscriptionGroupsOnLaunch`: every group with an update URL, quietly. */
    private suspend fun refreshSubscriptionsOnLaunch() {
        val response = io { V2Core.rpc("update_group") }
        if (response.optBoolean("ok")) merge(response)
        else if (response.optString("error") != "no groups with an update url") {
            android.util.Log.w("V2Open", "subscription refresh: ${response.optString("error")}")
        }
    }

    /**
     * The Mac pings every config once a minute (`startAutoPing`). On the phone only while the app
     * is on screen, without toasts or row spinners, so latencies are fresh when the list is opened.
     */
    private var autoPingJob: Job? = null
    private var autoPinging = false
    private var lastAutoPingAt = 0L

    /** (Re)starts the loop: one round now, then one a minute while the app is on screen. */
    private fun startAutoPing() {
        autoPingJob?.cancel()
        autoPingJob = scope.launch {
            while (true) {
                val started = System.currentTimeMillis()
                autoPingRound()
                delay((AUTO_PING_MS - (System.currentTimeMillis() - started)).coerceAtLeast(5_000))
            }
        }
    }

    /**
     * One `ping` for every config: the core probes them in parallel outside its lock, writes the
     * library once and answers with one state (it used to be one call, one library write and one
     * list rebuild per config).
     */
    private suspend fun autoPingRound() {
        if (!foreground || autoPinging || pingingIds.isNotEmpty()) return
        if (groups.none { (it.optJSONArray("profiles")?.length() ?: 0) > 0 }) return
        autoPinging = true
        lastAutoPingAt = System.currentTimeMillis()
        try {
            val response = io { V2Core.rpc("ping") }
            if (response.optBoolean("ok", true)) merge(response)
        } finally {
            autoPinging = false
        }
    }

    fun refresh() {
        scope.launch {
            val response = io { V2Core.rpc("state").also { keepSameGroups(it.optJSONObject("data")) } }
            response.optJSONObject("data")?.let { state = it }
        }
    }

    @Volatile private var lastGroups: Pair<String, JSONArray>? = null

    /**
     * Polls return a fresh `groups` array every second even when nothing in it changed; reuse the
     * previous instance then (compared here, off the main thread) so pages that cache on it, such as
     * the Configs list, skip their work.
     */
    private fun keepSameGroups(data: JSONObject?) {
        lastGroups = reuseUnchangedGroups(data, lastGroups)
    }

    private fun merge(response: JSONObject) {
        val data = response.optJSONObject("data")
        if (data != null && data.has("settings")) state = data
        else if (data?.optJSONObject("state") != null) state = data.getJSONObject("state")
        else refresh()
    }

    fun set(key: String, value: Any) {
        scope.launch {
            val reply = io { V2Core.rpc("set", JSONObject().put("key", key).put("value", value)) }
            // `set` answers with the whole state; a second `state` call was redundant.
            if (reply.optBoolean("ok")) merge(reply) else refresh()
            V2Widget.update(context)
            val saved = reply.optJSONObject("data")?.optJSONObject("settings") ?: JSONObject(settings.toString()).put(key, value)
            if (key == "on_demand" || key == "on_demand_text") io { OnDemand.sync(context, saved, recheck = true) }
            if (key in autoUpdateKeys) {
                AutoUpdate.sync(context, saved)
            }
            if (key == "app_update_check") UpdateCheck.sync(context, saved)
            if (LiveRouting.applies(key)) scheduleRoutingReload()
        }
    }

    private var routingReload: Job? = null

    /**
     * App tunnel edits made while connected used to wait for the next connect. Like the Mac's
     * `scheduleRoutingReload`: once the edits settle, rebuild the config and restart the tunnel with it.
     */
    private fun scheduleRoutingReload() {
        if (VpnState.status.value != VpnStatus.Started) return
        routingReload?.cancel()
        routingReload = scope.launch {
            delay(LiveRouting.SETTLE_MS)
            if (connecting || VpnState.status.value != VpnStatus.Started) return@launch
            io { Tunnel.plan(context) }.fold(
                onSuccess = {
                    // Disconnected while the new config was built: don't start the tunnel again.
                    if (connecting || VpnState.status.value != VpnStatus.Started) {
                        if (!connecting) io { runCatching { V2Core.rpc("disconnect") } }
                        return@fold
                    }
                    BoxVpnService.start(context, it)
                    showToast(t("coreReloaded"), ToastTone.Success)
                },
                onFailure = { showToast(it.message?.let { m -> Tunnel.localizeError(context, m) } ?: t("failed"), ToastTone.Error) },
            )
        }
    }

    private val autoUpdateKeys = setOf("sub_auto_update", "geo_auto_update", "auto_update")

    fun t(key: String): String = Locales.string(context, key, language)
    fun t(key: String, vars: Map<String, String>): String =
        vars.entries.fold(t(key)) { text, (name, value) -> text.replace("{$name}", value) }

    fun go(name: String) { page = name; stack.clear() }
    fun push(name: String) { stack.add(name) }
    fun pop() { if (stack.isNotEmpty()) stack.removeAt(stack.lastIndex) }

    fun showToast(text: String, tone: ToastTone = ToastTone.Info, actionLabel: String? = null, action: (() -> Unit)? = null) {
        val trimmed = text.trim()
        if (trimmed.isEmpty()) return
        val id = System.nanoTime()
        // Like the Mac's runToastAction: the toast closes before its action runs. No label means "Undo".
        val run = action?.let { act -> { if (toast?.id == id) toast = null; act() } }
        val item = Toast(id, trimmed, tone, if (action != null) actionLabel ?: t("undo") else null, run)
        toast = item
        scope.launch {
            delay(if (action != null) 8000 else 2400)
            if (toast?.id == item.id) toast = null
        }
    }

    fun profile(id: String): JSONObject? {
        if (id.isEmpty()) return null
        for (group in groups) for (p in group.optJSONArray("profiles").objects()) if (p.optString("id") == id) return p
        return null
    }

    /**
     * Cached: Home, the dock and the fixed button read it on every recomposition, and each read
     * walked every group. Recomputed only when the state (selection or groups) changes.
     */
    private val selectedProfileState by derivedStateOf { profile(settings.optString("selected_id")) }
    val selectedProfile: JSONObject? get() = selectedProfileState

    fun select(id: String) {
        val previous = settings.optString("selected_id")
        val running = VpnState.status.value == VpnStatus.Started
        scope.launch {
            merge(io { V2Core.rpc("select", JSONObject().put("id", id)) })
            V2Widget.update(context)
            // As on the Mac: picking another config while connected moves the tunnel to it, so the
            // notification, tile and Home show the config that is really in use.
            if (switchOnSelect(running, settings.optBoolean("smart_connect"), previous, id)) startTunnel(false)
        }
    }

    fun importText(text: String) {
        if (text.isBlank()) { showToast(t("clipboardEmpty"), ToastTone.Warning); return }
        importPayload(ImportPayload(text = text))
    }

    /** A picked or shared file: NPV binaries go as base64 `data`, everything else as text. */
    fun importUri(uri: Uri) {
        scope.launch {
            val (bytes, name) = io {
                val resolver = context.contentResolver
                val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                    if (c.moveToFirst()) c.getString(0) else null
                } ?: uri.lastPathSegment.orEmpty()
                runCatching { resolver.openInputStream(uri)?.use { it.readCapped() } }.getOrNull() to name
            }
            if (bytes == null || bytes.isEmpty()) { showToast(t("wrong"), ToastTone.Warning); return@launch }
            // A locked library (`.v2box`: V2OPEN1 or a zip) needs its password before `unseal`, as on the Mac.
            if (bytes.startsWith("V2OPEN1".toByteArray()) || bytes.startsWith(byteArrayOf(0x50, 0x4B))) {
                sheet = Sheet.Input("password", payload = ImportPayload(data = Base64.encodeToString(bytes, Base64.NO_WRAP), fileName = name, locked = true))
                return@launch
            }
            // Same split as the Mac `finishNpv`: readable NPV text goes as text, any other file that is not UTF-8 as data.
            val text = runCatching {
                Charsets.UTF_8.newDecoder().onMalformedInput(CodingErrorAction.REPORT).decode(ByteBuffer.wrap(bytes)).toString()
            }.getOrNull()
            importPayload(
                if (text == null || (name.endsWith(".npvt", true) || name.endsWith(".npvs", true)) && !isNpvText(text))
                    ImportPayload(data = Base64.encodeToString(bytes, Base64.NO_WRAP), fileName = name)
                else ImportPayload(text = text, fileName = name),
            )
        }
    }

    /** Geo file from the picker: copied to the cache, then `import_geo_asset_file` moves it into place. */
    fun importGeoUri(uri: Uri) {
        scope.launch {
            val path = io {
                val resolver = context.contentResolver
                val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                    if (c.moveToFirst()) c.getString(0) else null
                } ?: uri.lastPathSegment.orEmpty()
                val target = File(context.cacheDir, name.substringAfterLast('/').ifEmpty { "asset.dat" })
                // Geo files are tens of MB; still capped, at 10x the import limit.
                runCatching { resolver.openInputStream(uri)?.use { input -> target.outputStream().use { input.copyCapped(it, Limits.IMPORT_BYTES * 10) } } }
                    .getOrNull()?.takeIf { it }?.let { target } ?: run { target.delete(); null }
            }
            if (path == null) { showToast(t("wrong"), ToastTone.Warning); return@launch }
            // The copy is deleted whether or not the core took it (up to 200 MB in the cache).
            call(
                "import_geo_asset_file", JSONObject().put("path", path.path).put("name", path.name), ok = t("imported"),
                onError = { err -> path.delete(); showToast(err, ToastTone.Error) },
            ) { path.delete() }
        }
    }

    /**
     * A link opened from another app or a web page (`vless://…`, `v2open://import?text=…`, `sub://…`)
     * imports only after the user says yes: a page could otherwise add configs or make the app fetch
     * a subscription URL of its choosing. Files and Share still import directly (the user picked them).
     */
    fun confirmLinkImport(text: String) {
        if (text.isBlank()) return
        sheet = Sheet.Confirm(
            t("importLinkTitle"),
            t("importLinkHint") + "\n\n" + linkPreview(text),
            confirm = t("import"),
            icon = Icons.Filled.Link,
        ) { importText(text) }
    }

    fun importPayload(payload: ImportPayload, password: String = "") {
        if (payload.locked) { unsealPayload(payload, password); return }
        val args = JSONObject()
        payload.text?.let { args.put("text", it) }
        payload.data?.let { args.put("data", it) }
        if (payload.fileName.isNotEmpty()) args.put("file_name", payload.fileName)
        if (password.isNotEmpty()) args.put("password", password)
        if (payload.replace) args.put("replace", true)
        scope.launch {
            val response = io { V2Core.rpc("import", args) }
            if (!response.optBoolean("ok", true)) {
                val err = response.optString("error")
                // A backup's JSON replaces every config and setting; it may come from a link or
                // another app, so ask first (same sheet as restoring a backup).
                if (err == LIBRARY_CONFIRM) {
                    sheet = Sheet.Confirm(t("restore"), t("confirmRestore"), confirm = t("restore"), icon = Icons.Filled.Restore) {
                        importPayload(payload.copy(replace = true), password)
                    }
                    return@launch
                }
                if (err == "password required" || (err == "wrong password" && password.isNotEmpty())) {
                    if (err == "wrong password") showToast(importFailure(err), ToastTone.Error)
                    sheet = Sheet.Input("password", payload = payload)
                    return@launch
                }
                showToast(importFailure(err), ToastTone.Error)
            } else {
                merge(response)
                sheet = null
                val insecure = response.optJSONObject("data")?.optBoolean("insecure_url") == true
                if (insecure) showToast(t("insecureSubscription"), ToastTone.Warning)
                else showToast(t("imported"), ToastTone.Success)
                showImportNote(response)
            }
        }
    }

    /** `unseal` for a locked `.v2box` picked under Add → File (the Mac's `lockedImportKind == "v2box"`). */
    private fun unsealPayload(payload: ImportPayload, password: String) {
        scope.launch {
            val response = io { V2Core.rpc("unseal", JSONObject().put("text", payload.data.orEmpty()).put("password", password)) }
            if (!response.optBoolean("ok", true)) {
                showToast(importFailure(response.optString("error")), ToastTone.Error)
                sheet = Sheet.Input("password", payload = payload)
                return@launch
            }
            merge(response)
            sheet = null
            showToast(t("imported"), ToastTone.Success)
            showImportNote(response)
        }
    }

    /** `CreatorNoteSheet` after any import whose library carries a note (`mergeState` on the Mac). */
    private fun showImportNote(response: JSONObject) {
        val data = response.optJSONObject("data") ?: return
        val note = (data.optString("import_note").ifEmpty { data.optJSONObject("state")?.optString("import_note").orEmpty() }).trim()
        if (note.isNotEmpty()) sheet = Sheet.Note(note)
    }

    fun importFailure(err: String): String = when (err) {
        "wrong password" -> t("wrongPassword")
        "password required" -> t("npvPasswordHint")
        "recipient key required" -> t("npvRecipient")
        "could not read that config" -> t("wrong")
        "this group has no update url" -> t("groupNoUpdateUrl")
        "no groups with an update url" -> t("noGroupUpdateUrl")
        "" -> t("failed")
        else -> err
    }

    /**
     * Ping every config (no args), one group or one config, like the Mac `pingProfiles`: one config at
     * a time, the selected one first, each row updating as soon as its result is in. Configs already
     * being pinged are skipped, so other rows' buttons keep working. `throughput_test` adds a download.
     */
    fun ping(groupId: String? = null, id: String? = null) {
        val all = groups.filter { groupId == null || it.optString("id") == groupId }
            .flatMap { it.optJSONArray("profiles").objects() }.map { it.optString("id") }.filter { it.isNotEmpty() }
        val wanted = if (id != null) listOf(id) else all
        val selected = settings.optString("selected_id")
        val ordered = wanted.filter { it !in pingingIds }.sortedBy { if (it == selected) 0 else 1 }
        if (ordered.isEmpty()) return
        // Ping all / ping group: show results fastest-first (same as the Mac app).
        if (id == null && sortBy != "ping") set("sort_by", "ping")
        val throughput = settings.optBoolean("throughput_test")
        pingingIds.addAll(ordered)
        showToast(t("pinging"))
        scope.launch {
            var failed: String? = null
            for (pid in ordered) {
                val args = JSONObject().put("id", pid)
                if (throughput) args.put("throughput", true)
                val response = io { V2Core.rpc("ping", args) }
                pingingIds.remove(pid)
                if (!response.optBoolean("ok", true)) failed = response.optString("error").ifEmpty { t("failed") }
                else merge(response)
            }
            if (failed != null) showToast(failed, ToastTone.Error) else showToast(t("pingDone"), ToastTone.Success)
        }
    }

    fun pingAll() = ping()

    /** Refresh one subscription, or every group with an update URL when [groupId] is empty. */
    fun updateGroup(groupId: String = "") {
        rpc("update_group", JSONObject().put("id", groupId)) { response ->
            if (!response.optBoolean("ok", true)) {
                val err = response.optString("error")
                if (err == "this group has no update url") {
                    groups.firstOrNull { it.optString("id") == groupId }?.let { sheet = Sheet.Input("group_url", it.optString("url"), it) }
                }
                showToast(importFailure(err), ToastTone.Error)
            } else {
                merge(response)
                showToast(t("subRefreshed"), ToastTone.Success)
            }
        }
    }

    fun setGroupUrl(group: JSONObject, url: String) {
        val gid = group.optString("id")
        rpc("set_group_url", JSONObject().put("id", gid).put("url", url.trim())) { response ->
            if (!response.optBoolean("ok", true)) { showToast(importFailure(response.optString("error")), ToastTone.Error); return@rpc }
            merge(response)
            sheet = null
            showToast(t("saved"), ToastTone.Success)
        }
    }

    fun renameGroup(group: JSONObject, name: String) {
        if (name.isBlank()) { showToast(t("groupNameRequired"), ToastTone.Warning); return }
        rpc("rename_group", JSONObject().put("id", group.optString("id")).put("name", name.trim())) { response ->
            if (!response.optBoolean("ok", true)) { showToast(response.optString("error", t("failed")), ToastTone.Error); return@rpc }
            merge(response)
            sheet = null
            showToast(t("saved"), ToastTone.Success)
        }
    }

    fun pinGroup(group: JSONObject) {
        rpc("pin_group", JSONObject().put("id", group.optString("id")).put("pinned", !group.optBoolean("pinned"))) { merge(it) }
    }

    fun isRemote(group: JSONObject) = group.optString("kind") == "remote" || group.optString("url").isNotBlank()

    /** Asks first, deletes the group, then offers Undo (`restore_group`) like the Mac toast. */
    fun clearGroup(group: JSONObject) {
        val remote = isRemote(group)
        val title = t(if (remote) "deleteSubscription" else "deleteGroup")
        sheet = Sheet.Confirm(title, t(if (remote) "confirmDeleteSubscription" else "confirmDeleteGroup")) {
            val snapshot = JSONObject(group.toString())
            val name = group.optString("name").ifEmpty { t("local") }
            rpc("clear_group", JSONObject().put("id", group.optString("id"))) { response ->
                if (!response.optBoolean("ok", true)) { showToast(response.optString("error", t("failed")), ToastTone.Error); return@rpc }
                merge(response)
                showToast(t(if (remote) "subscriptionDeleted" else "groupDeleted", mapOf("name" to name)), ToastTone.Info, t("undo")) {
                    rpc("restore_group", JSONObject().put("group", snapshot)) { restored ->
                        if (!restored.optBoolean("ok", true)) showToast(restored.optString("error", t("failed")), ToastTone.Error)
                        else { merge(restored); showToast(t("groupRestored"), ToastTone.Success) }
                    }
                }
            }
        }
    }

    fun deleteProfile(id: String) {
        rpc("delete", JSONObject().put("id", id)) { merge(it) }
    }

    fun openGroupShare(groupId: String) {
        rpc("group_share", JSONObject().put("id", groupId)) { response ->
            if (!response.optBoolean("ok", true)) { showToast(response.optString("error").ifEmpty { t("failed") }, ToastTone.Error); return@rpc }
            sheet = Sheet.GroupShare(groupId, response.optJSONObject("data") ?: JSONObject())
        }
    }

    fun copyGroupLinks(groupId: String) {
        rpc("export_group", JSONObject().put("id", groupId)) { copy(it.optJSONObject("data")?.optString("text").orEmpty()) }
    }

    fun shareGroupLinks(groupId: String) {
        rpc("export_group", JSONObject().put("id", groupId)) { share(it.optJSONObject("data")?.optString("text").orEmpty()) }
    }

    /** `profile_json`: key is "xray" or "singbox". */
    fun copyProfileJson(id: String, key: String) {
        rpc("profile_json", JSONObject().put("id", id)) { copy(it.optJSONObject("data")?.optString(key).orEmpty()) }
    }

    val glassy: Boolean by derivedStateOf { settings.optBoolean("glassy", false) }

    val routes: List<JSONObject> get() = state.optJSONArray("routes").objects()
    val routeSets: List<JSONObject> get() = state.optJSONArray("route_sets").objects()
    val geoAssets: List<JSONObject> get() = state.optJSONArray("geo_assets").objects()
    val backups: List<JSONObject> get() = state.optJSONArray("backups").objects()

    /** One RPC off the main thread, for pages that read data the state does not carry (Logs). */
    suspend fun rpcNow(method: String, args: JSONObject = JSONObject()): JSONObject = io { V2Core.rpc(method, args) }

    /**
     * The Mac's NSSavePanel flow on Android: the core writes [method]'s file into the cache
     * (`path` arg), then it is copied to the document the user picked.
     */
    fun exportTo(uri: Uri, method: String, args: JSONObject, fileName: String) {
        scope.launch {
            val temp = File(context.cacheDir, fileName)
            val response = io { V2Core.rpc(method, JSONObject(args.toString()).put("path", temp.path)) }
            if (!response.optBoolean("ok")) {
                io { temp.delete() }
                // The picker already created an empty document; do not leave it behind.
                io { runCatching { android.provider.DocumentsContract.deleteDocument(context.contentResolver, uri) } }
                showToast(response.optString("error").ifEmpty { t("failed") }, ToastTone.Error)
                return@launch
            }
            val copied = io {
                runCatching {
                    context.contentResolver.openOutputStream(uri, "wt")?.use { out -> temp.inputStream().use { it.copyTo(out) } }
                }.isSuccess.also {
                    // The unencrypted backup must not stay in the cache, even when the copy failed.
                    temp.delete()
                }
            }
            showToast(if (copied) t("saved") else t("failed"), if (copied) ToastTone.Success else ToastTone.Error)
        }
    }

    /** Writes [text] to the picked document (log export). */
    fun writeTo(uri: Uri, text: String) {
        scope.launch {
            val ok = io { runCatching { context.contentResolver.openOutputStream(uri, "wt")?.use { it.write(text.toByteArray()) } }.isSuccess }
            showToast(if (ok) t("saved") else t("failed"), if (ok) ToastTone.Success else ToastTone.Error)
        }
    }

    /** The Mac's NSOpenPanel flow: the picked file is copied to the cache and [method] reads it from `path`. */
    fun importFrom(uri: Uri, method: String, args: JSONObject = JSONObject()) {
        scope.launch {
            val temp = io {
                val target = File(context.cacheDir, "import-" + System.nanoTime())
                runCatching { context.contentResolver.openInputStream(uri)?.use { input -> target.outputStream().use { input.copyCapped(it) } } }
                    .getOrNull()?.takeIf { it }?.let { target } ?: run { target.delete(); null }
            }
            if (temp == null) { showToast(t("wrong"), ToastTone.Warning); return@launch }
            val response = io { V2Core.rpc(method, JSONObject(args.toString()).put("path", temp.path)) }
            temp.delete()
            if (!response.optBoolean("ok")) {
                showToast(response.optString("error").ifEmpty { t("failed") }, ToastTone.Error)
                return@launch
            }
            merge(response)
            showToast(t("imported"), ToastTone.Success)
            val note = response.optJSONObject("data")?.optString("import_note").orEmpty().trim()
            if (note.isNotEmpty()) sheet = Sheet.Note(note)
        }
    }

    /** Rule open on the "route_editor" page; null fields mean a new rule. */
    var routeDraft by mutableStateOf(JSONObject())

    /** Geo asset being downloaded ("all" for Update all); drives the row spinners. */
    val geoBusy = mutableStateListOf<String>()

    /**
     * Runs [method] off the main thread. An error shows its stable string as a toast;
     * success merges the returned state, shows [ok] if given, then runs [then].
     */
    fun call(method: String, args: JSONObject = JSONObject(), ok: String? = null, onError: ((String) -> Unit)? = null, then: (JSONObject) -> Unit = {}) {
        scope.launch {
            val response = io { V2Core.rpc(method, args) }
            if (!response.optBoolean("ok")) {
                val err = response.optString("error").ifEmpty { t("failed") }
                if (onError != null) onError(err) else showToast(err, ToastTone.Error)
                return@launch
            }
            merge(response)
            if (ok != null) showToast(ok, ToastTone.Success)
            then(response)
        }
    }

    /** Geo downloads take seconds; [geoBusy] shows which row spins meanwhile. */
    fun updateGeo(name: String?) {
        // Rows download side by side like on the Mac; only the same row (or a running Update all) waits.
        val key = name ?: "all"
        if (key in geoBusy || "all" in geoBusy) return
        geoBusy.add(key)
        scope.launch {
            val response = io { if (name == null) V2Core.rpc("update_all_geo_assets") else V2Core.rpc("update_geo_asset", JSONObject().put("name", name)) }
            geoBusy.remove(key)
            if (!response.optBoolean("ok")) showToast(response.optString("error").ifEmpty { t("failed") }, ToastTone.Error)
            else { merge(response); showToast(t("imported"), ToastTone.Success) }
        }
    }

    /** Profile fields being edited on the "editor" page (`Model.draft` on the Mac). */
    val draft = mutableStateMapOf<String, Any?>()

    /** Opens the editor: a blank VLESS/Reality config (Add → Manual config) or a copy of [profile]. */
    fun openEditor(profile: JSONObject? = null) {
        draft.clear()
        if (profile == null) {
            draft.putAll(mapOf("protocol" to "vless", "remark" to "", "address" to "", "port" to 443, "uuid" to "", "network" to "tcp", "tls" to "reality", "encryption" to "none"))
        } else {
            val data = profile.optJSONObject("data") ?: profile
            for (key in data.keys()) draft[key] = data.opt(key)
            draft["id"] = profile.optString("id")
        }
        sheet = null
        push("editor")
    }

    /** `save_profile`: new configs go to the Local group, existing ones are replaced in place. */
    fun saveDraft() {
        val profile = JSONObject()
        for ((key, value) in draft) {
            profile.put(key, if (key == "port") value.toString().trim().toIntOrNull() ?: 0 else value ?: JSONObject.NULL)
        }
        scope.launch {
            val response = io { V2Core.rpc("save_profile", JSONObject().put("profile", profile)) }
            if (!response.optBoolean("ok")) { showToast(response.optString("error").ifEmpty { t("failed") }, ToastTone.Error); return@launch }
            merge(response)
            pop()
            showToast(t("saved"), ToastTone.Success)
        }
    }

    /** `warp_create`: registers with Cloudflare (network), adds the WARP profile; [done] gets success. */
    /** An RPC that answers with the new state (`clean_ip_apply`, `fragment_apply`): merge it and toast [okText]. */
    fun applyAndToast(method: String, args: JSONObject, okText: String) {
        scope.launch {
            val response = io { V2Core.rpc(method, args) }
            if (!response.optBoolean("ok")) {
                showToast(response.optString("error").ifEmpty { t("failed") }, ToastTone.Error)
                return@launch
            }
            merge(response)
            showToast(okText, ToastTone.Success)
        }
    }

    fun warpCreate(name: String, license: String, wow: Boolean, done: (Boolean) -> Unit) {
        scope.launch {
            val args = JSONObject().put("name", name.trim()).put("license", license.trim()).put("wow", wow)
            val response = io { V2Core.rpc("warp_create", args) }
            if (!response.optBoolean("ok")) {
                showToast(response.optString("error").ifEmpty { t("failed") }, ToastTone.Error)
                done(false)
                return@launch
            }
            merge(response)
            showToast(t("warpCreated"), ToastTone.Success)
            done(true)
        }
    }

    /** `warp_license` / `warp_register` from the editor, then reload the draft from the updated profile. */
    fun warpAction(method: String, args: JSONObject) {
        val id = args.optString("id")
        scope.launch {
            val response = io { V2Core.rpc(method, args) }
            if (!response.optBoolean("ok")) { showToast(response.optString("error").ifEmpty { t("failed") }, ToastTone.Error); return@launch }
            merge(response)
            groups.flatMap { it.optJSONArray("profiles").objects() }.firstOrNull { it.optString("id") == id }?.let { p ->
                val data = p.optJSONObject("data") ?: p
                draft.clear()
                for (key in data.keys()) draft[key] = data.opt(key)
                draft["id"] = id
            }
            showToast(t("saved"), ToastTone.Success)
        }
    }

    /** Settings → "Reset appearance" (the Mac row, minus the desktop-only keys). */
    /**
     * The fixed connect button (Settings → Appearance), as the Mac's `showFixedPower`. Hidden on
     * Home (it keeps its big button), on Configs while its dock shows, since the dock has its own power button, and while a sheet is open.
     */
    val showFixedPower: Boolean get() {
        val s = settings
        if (!s.optBoolean("fab_fixed") || sheet != null) return false
        // Home keeps its own big connect button, so the docked one is hidden there (as on the Mac).
        if (current == "home" || s.optBoolean("fab_home_only")) return false
        return !(current == "configs" && selectedProfile != null)
    }

    /** The app icon in use (the enabled launcher alias), to tell when a new pick is still pending. */
    /** Read off the main thread at start and on every return to the app (the alias changes when it is left). */
    var appliedIcon by mutableStateOf("default")
        private set

    private fun refreshAppliedIcon() {
        scope.launch { appliedIcon = withContext(Dispatchers.IO) { AppIcon.current(context) } }
    }

    fun resetAppearance() {
        scope.launch {
            // One `set_many` (one library write) instead of seven `set` calls.
            val values = JSONObject()
                .put("theme", "dark").put("glassy", false).put("connect_button_size", "medium").put("app_icon", "default")
                .put("legacy_slider", false).put("fab_fixed", false).put("fab_home_only", false)
            val reply = io { V2Core.rpc("set_many", JSONObject().put("values", values)) }
            if (reply.optBoolean("ok")) merge(reply) else refresh()
            showToast(t("saved"), ToastTone.Success)
        }
    }

    /** `reset` (settings to defaults, configs kept) or `erase` (configs removed), after a confirm sheet. */
    fun confirmWipe(method: String) {
        val title = t(method)
        val icon = if (method == "reset") Icons.Filled.Restore else null
        sheet = Sheet.Confirm(title, t(if (method == "reset") "confirmReset" else "confirmErase"), confirm = title, icon = icon) {
            rpc(method) { response ->
                merge(response)
                showToast(t("saved"), ToastTone.Success)
            }
        }
    }

    fun copy(text: String, done: String? = null) {
        if (text.isBlank()) { showToast(t("nothingToShare"), ToastTone.Warning); return }
        val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText("V2Open", text))
        showToast(done ?: t("copied"), ToastTone.Success)
    }

    /** The Mac's "Copy QR image": on Android the QR as a PNG in the share sheet (most apps cannot paste images). */
    fun shareQrImage(title: String, link: String) {
        if (link.isBlank()) { showToast(t("nothingToShare"), ToastTone.Warning); return }
        scope.launch {
            val uri = io {
                runCatching {
                    val bitmap = app.v2open.ui.QrCodec.image(link, 720)?.asAndroidBitmap() ?: return@runCatching null
                    val dir = File(context.cacheDir, "share").apply { mkdirs() }
                    val name = title.replace(Regex("[^\\p{L}\\p{N}._-]+"), "_").trim('_').ifEmpty { "config" }.take(60)
                    val file = File(dir, "$name-qr.png")
                    file.outputStream().use { bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }
                    androidx.core.content.FileProvider.getUriForFile(context, "${context.packageName}.files", file)
                }.getOrNull()
            }
            if (uri == null) { showToast(t("failed"), ToastTone.Error); return@launch }
            val send = Intent(Intent.ACTION_SEND).setType("image/png").putExtra(Intent.EXTRA_STREAM, uri)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            send.clipData = ClipData.newRawUri(title, uri)
            context.startActivity(Intent.createChooser(send, t("share")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    }

    /** Same snippet as the Mac `ClashYAML.make` (one proxy). */
    fun copyClashYaml(profile: JSONObject) = copy(ClashYaml.make(profile.optJSONObject("data") ?: profile), t("saved"))

    /** Android share sheet with plain text (links). */
    fun share(text: String) {
        if (text.isBlank()) { showToast(t("nothingToShare"), ToastTone.Warning); return }
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
        context.startActivity(Intent.createChooser(send, t("share")).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    val sortOrder = listOf("default", "name", "ping", "download", "upload", "time")
    val sortBy: String get() = settings.optString("sort_by", "default").ifEmpty { "default" }
    fun cycleSort() = set("sort_by", sortOrder[(sortOrder.indexOf(sortBy) + 1) % sortOrder.size])

    /** Runs an RPC off the main thread and hands the reply back on it. */
    private fun rpc(method: String, args: JSONObject = JSONObject(), done: (JSONObject) -> Unit) {
        scope.launch { done(io { V2Core.rpc(method, args) }) }
    }

    val connected: Boolean get() = vpnStatus == VpnStatus.Started

    fun toggleConnection() {
        // A tap while connecting cancels, like the Mac's button.
        if (connected || connecting || VpnState.status.value == VpnStatus.Started) disconnect() else connect()
    }

    /** Connect once the first state has loaded (the widget can open the app straight into Connect). */
    fun connectWhenReady() {
        scope.launch {
            // At most 15 s: if the core never loads, give up instead of spinning forever.
            val loaded = withTimeoutOrNull(15_000) { while (!state.has("settings")) delay(50); true } ?: false
            if (loaded) connect() else showToast(t("failed"), ToastTone.Error)
        }
    }

    fun connect() {
        if (connecting) return
        val smart = settings.optBoolean("smart_connect")
        if (!smart && selectedProfile == null) {
            showToast(t("none"), ToastTone.Warning)
            return
        }
        val consent = VpnService.prepare(context)
        if (consent != null) {
            pendingSmart = smart
            requestVpnPermission?.invoke(consent) ?: showToast(t("failed"), ToastTone.Error)
            return
        }
        startTunnel(smart)
    }

    fun onVpnPermission(granted: Boolean) {
        val smart = pendingSmart ?: return
        pendingSmart = null
        if (granted) startTunnel(smart) else showToast(t("vpnPermissionDenied"), ToastTone.Warning)
    }

    fun disconnect() {
        // The button flips at once; the service reports Stopped as soon as it starts closing.
        val cancelled = connecting && VpnState.status.value != VpnStatus.Started
        connecting = false
        connectGen++
        planWatch?.cancel()
        BoxVpnService.stop(context)
        if (cancelled) showToast(t("connectCancelled"), ToastTone.Warning)
    }

    private fun startTunnel(smart: Boolean) {
        connecting = true
        val gen = ++connectGen
        showToast(t(if (smart) "smartConnectProgress" else "connecting"))
        planWatch?.cancel()
        planWatch = scope.launch {
            delay(PLAN_TIMEOUT_MS)
            if (connecting && gen == connectGen) {
                connecting = false
                connectGen++
                BoxVpnService.stop(context)
                showToast(t("connectTimedOut"), ToastTone.Error)
            }
        }
        scope.launch {
            val plan = io { Tunnel.plan(context, smart) }
            // Disconnect tapped (or timed out, or a newer Connect) while the config was being built.
            val outcome = planOutcome(connecting, gen, connectGen)
            if (outcome == PlanOutcome.Start) planWatch?.cancel()
            plan.fold(
                onSuccess = {
                    when (outcome) {
                        PlanOutcome.Start -> BoxVpnService.start(context, it)
                        // The plan already started xray / helpers; stop them.
                        PlanOutcome.StopHelpers -> io { runCatching { V2Core.rpc("disconnect") } }
                        PlanOutcome.Ignore -> {}
                    }
                },
                onFailure = {
                    if (outcome != PlanOutcome.Start) return@fold
                    connecting = false
                    showToast(it.message?.let { m -> Tunnel.localizeError(context, m) } ?: t("failed"), ToastTone.Error)
                },
            )
        }
    }

    private fun onVpnStatus(status: VpnStatus) {
        // Right away, on the main thread: the button and timer follow the service, not the next poll.
        vpnStatus = status
        if (status == VpnStatus.Stopped || status is VpnStatus.Failed) runtimeValue = stoppedRuntime(runtimeValue)
        when (status) {
            VpnStatus.Starting -> connecting = true
            // The service reports mark_connected / disconnect to the core; here the UI only follows.
            VpnStatus.Started -> scope.launch {
                refresh()
                // Opening the app while the tile or always-on VPN already runs the tunnel shows no toast.
                if (connecting) showToast(t("connected"), ToastTone.Success)
                connecting = false
                startPolling()
            }
            is VpnStatus.Failed -> scope.launch {
                pollJob?.cancel()
                connecting = false
                refresh()
                showToast(Tunnel.localizeError(context, status.message), ToastTone.Error)
            }
            VpnStatus.Stopped -> scope.launch {
                pollJob?.cancel()
                connecting = false
                refresh()
                // The service sends `disconnect` to the core after it stopped: read the result too.
                delay(STOP_SETTLE_MS)
                if (vpnStatus == VpnStatus.Stopped) refresh()
            }
        }
    }

    /**
     * Refresh while the tunnel runs, as on the Mac: every second on Home and Configs (timer,
     * speeds), every 4 s elsewhere, and not at all while the app is off screen. Each tick reads only
     * the light `runtime` RPC; the whole `state` (every group, route and geo file, parsed and
     * diffed) comes every [FULL_REFRESH_MS], which used to be every second and made the app lag
     * while connected.
     */
    private fun startPolling() {
        pollJob?.cancel()
        pollJob = scope.launch {
            var fullAt = System.currentTimeMillis()
            while (true) {
                delay(if (current == "home" || current == "configs") 1000 else 4000)
                if (!foreground) continue
                val now = System.currentTimeMillis()
                if (pollNeedsFullState(now, fullAt)) {
                    fullAt = now
                    refresh()
                } else {
                    io { V2Core.rpc("runtime") }.optJSONObject("data")?.let { runtimeValue = it }
                }
            }
        }
    }

    /** The app came back on screen: pick up what background jobs (subscriptions, geo) changed. */
    fun onForeground() {
        foreground = true
        refreshAppliedIcon()
        refresh()
        // Back in the app: ping every config again (not on a quick app switch), like a fresh start.
        if (coreReady.isCompleted && autoPingDueOnOpen(lastAutoPingAt, System.currentTimeMillis())) startAutoPing()
    }

    /** Completed once [boot] opened the core; every call below waits for it (a share link can arrive first). */
    private val coreReady = kotlinx.coroutines.CompletableDeferred<Unit>()

    private suspend fun <T> io(block: () -> T): T {
        coreReady.await()
        return withContext(Dispatchers.IO) { block() }
    }
}

/** Opening the app pings every config, unless the last round was this recent (a quick app switch). */
internal const val OPEN_PING_GAP_MS = 30_000L

internal fun autoPingDueOnOpen(lastRoundAt: Long, now: Long): Boolean = now - lastRoundAt >= OPEN_PING_GAP_MS

/** After a stop, when the core has its `disconnect` (sent by the service) and is read once more. */
internal const val STOP_SETTLE_MS = 1_500L

/** The runtime as the UI shows it once the tunnel stopped: no speeds, not connected (errors kept). */
internal fun stoppedRuntime(runtime: JSONObject): JSONObject = JSONObject(runtime.toString()).apply {
    put("connected", false)
    put("upload_speed", 0)
    put("download_speed", 0)
    if (optString("phase") == "connecting" || optString("phase") == "connected") put("phase", "idle")
}

/** How often the poll while connected reads the whole `state` instead of just `runtime`. */
internal const val FULL_REFRESH_MS = 30_000L

internal fun pollNeedsFullState(now: Long, lastFull: Long): Boolean = now - lastFull >= FULL_REFRESH_MS

/**
 * Puts [last]'s `groups` array into [data] when the new one has the same content, so the
 * instance stays the same across polls; returns what to remember for the next poll.
 */
internal fun reuseUnchangedGroups(data: JSONObject?, last: Pair<String, JSONArray>?): Pair<String, JSONArray>? {
    val groups = data?.optJSONArray("groups") ?: return last
    val text = groups.toString()
    if (last != null && last.first == text) {
        data.put("groups", last.second)
        return last
    }
    return text to groups
}

private fun ByteArray.startsWith(prefix: ByteArray): Boolean =
    size >= prefix.size && prefix.indices.all { this[it] == prefix[it] }

fun JSONArray?.objects(): List<JSONObject> =
    if (this == null) emptyList() else (0 until length()).mapNotNull { optJSONObject(it) }

/** Port of `LocaleStore`: reads the same JSON files the macOS app ships (copied into assets/Locales). */
object Locales {
    val options = listOf(
        "en" to "English", "fa" to "فارسی", "ar" to "العربية", "id" to "Indonesia", "ru" to "Русский",
        "tr" to "Türkçe", "uk" to "Українська", "vi" to "Tiếng Việt", "zh" to "中文", "zh-Hans" to "简体中文",
    )
    // Read from the UI, the widget, the tunnel and On Demand threads: a plain HashMap could corrupt.
    private val cache = java.util.concurrent.ConcurrentHashMap<String, Map<String, String>>()

    /** Loads [language] (and English, the fallback) ahead of the first screen, off the main thread. */
    fun warm(context: Context, language: String) {
        string(context, "connected", language)
    }

    fun string(context: Context, key: String, language: String): String =
        table(context, language)[key] ?: table(context, "en")[key] ?: key

    private fun table(context: Context, code: String): Map<String, String> = cache.getOrPut(code) {
        runCatching {
            val json = JSONObject(context.assets.open("Locales/$code.json").bufferedReader().use { it.readText() })
            json.keys().asSequence().associateWith { json.optString(it) }
        }.getOrDefault(emptyMap())
    }
}

/** NPV text exports (`NPVT1…`) are imported as text; the same prefixes in binary files go as data. */
fun isNpvText(text: String): Boolean {
    val t = text.trim()
    return t.startsWith("NPVT1") || t.startsWith("NPVTSUB1") || t.startsWith("NPVO1") || t.startsWith("NPVS")
}
