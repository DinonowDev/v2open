package app.v2open.vpn

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.pm.ApplicationInfo
import app.v2open.core.AppUpdate
import app.v2open.core.V2Core
import org.json.JSONObject

/**
 * The Mac `AppUpdater` loop on Android: while `app_update_check` is on, a periodic job looks at the
 * latest GitHub release every 6 hours (also while the app is closed) and posts one notification per
 * new version. Tapping it opens the app, where the update banner downloads and installs the APK.
 * Debug builds never check by themselves, like the Mac's V2Open-Dev.
 */
object UpdateCheck {
    const val JOB_ID = 4202
    private const val PERIOD_MS = 6 * 60 * 60 * 1000L
    private const val PREFS = "update"
    private const val NOTIFIED = "notified"

    fun devBuild(context: Context): Boolean = context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0

    /** Schedules or cancels the job to match `app_update_check`. */
    fun sync(context: Context, settings: JSONObject) {
        val app = context.applicationContext
        val scheduler = app.getSystemService(JobScheduler::class.java) ?: return
        if (!settings.optBoolean("app_update_check", true) || devBuild(app)) {
            scheduler.cancel(JOB_ID)
            return
        }
        if (scheduler.getPendingJob(JOB_ID) != null) return
        val job = JobInfo.Builder(JOB_ID, ComponentName(app, UpdateCheckJob::class.java))
            .setPeriodic(PERIOD_MS)
            .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
            .setPersisted(true)
            .build()
        scheduler.schedule(job)
    }

    /** One notification per version (the Mac's `v2open.update.notified`), not for a version the user dismissed. */
    fun notifyOnce(context: Context, release: AppUpdate.Release) {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val marker = release.version.display
        if (!shouldNotify(marker, prefs.getString(NOTIFIED, null), prefs.getString("dismissed", null))) return
        prefs.edit().putString(NOTIFIED, marker).apply()
        Alerts.update(context, marker)
    }

    /** Pure part of [notifyOnce], unit tested. */
    fun shouldNotify(version: String, notified: String?, dismissed: String?): Boolean =
        version.isNotEmpty() && version != notified && version != dismissed

    /** The background check: core settings, then GitHub. Network: off the main thread. */
    fun run(context: Context) {
        Tunnel.ensureCore(context)
        val settings = V2Core.rpc("state").optJSONObject("data")?.optJSONObject("settings") ?: JSONObject()
        if (!settings.optBoolean("app_update_check", true) || devBuild(context)) return
        val release = runCatching { AppUpdate.fetchLatest() }.getOrNull() ?: return
        val pkg = context.packageManager.getPackageInfo(context.packageName, 0)
        val build = if (android.os.Build.VERSION.SDK_INT >= 28) pkg.longVersionCode.toInt() else @Suppress("DEPRECATION") pkg.versionCode
        if (release.version.isNewer(AppUpdate.parse(pkg.versionName ?: "0.0.0", build))) notifyOnce(context, release)
    }
}

class UpdateCheckJob : JobService() {
    override fun onStartJob(params: JobParameters): Boolean {
        Thread({
            try {
                UpdateCheck.run(applicationContext)
            } catch (error: Throwable) {
                android.util.Log.w("V2Open", "update check: ${error.message}")
            } finally {
                jobFinished(params, false)
            }
        }, "update-check").start()
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean = true
}
