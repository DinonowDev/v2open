package app.v2open.vpn

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import app.v2open.core.V2Core
import org.json.JSONObject

/**
 * Group and geo auto-update in the background. The core's `tick` already knows what is due
 * (`sub_auto_interval_hours`, `geo_auto_interval_hours` and the last-run times), so the job only
 * calls it every hour while the app is closed, like the Mac's tick timer while the app runs.
 * Plain JobScheduler: periodic, needs a network, kept across reboots.
 */
object AutoUpdate {
    const val JOB_ID = 4201
    private const val PERIOD_MS = 60 * 60 * 1000L

    fun enabled(settings: JSONObject): Boolean =
        settings.optBoolean("sub_auto_update") ||
            settings.optBoolean("geo_auto_update", settings.optBoolean("auto_update"))

    /** Schedules or cancels the job to match the settings. */
    fun sync(context: Context, settings: JSONObject) {
        val app = context.applicationContext
        val scheduler = app.getSystemService(JobScheduler::class.java)
        if (!enabled(settings)) {
            scheduler.cancel(JOB_ID)
            return
        }
        if (scheduler.getPendingJob(JOB_ID) != null) return
        val job = JobInfo.Builder(JOB_ID, ComponentName(app, AutoUpdateJob::class.java))
            .setPeriodic(PERIOD_MS)
            .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
            .setPersisted(true)
            .build()
        scheduler.schedule(job)
    }
}

class AutoUpdateJob : JobService() {
    override fun onStartJob(params: JobParameters): Boolean {
        Thread({
            try {
                Tunnel.ensureCore(applicationContext)
                // Runs the due downloads outside the core lock and saves the results (see `offlock.rs`).
                V2Core.rpc("tick").optJSONObject("data")?.let { Alerts.subscriptions(applicationContext, it) }
            } finally {
                jobFinished(params, false)
            }
        }, "auto-update").start()
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean = true
}
