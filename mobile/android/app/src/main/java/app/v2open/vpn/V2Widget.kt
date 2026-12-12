package app.v2open.vpn

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.text.TextPaint
import android.text.TextUtils
import android.util.TypedValue
import androidx.core.content.res.ResourcesCompat
import kotlin.math.ceil
import android.widget.RemoteViews
import app.v2open.MainActivity
import app.v2open.R
import app.v2open.core.Locales

/** Home-screen widget: shows the tunnel state and connects or disconnects with the button. */
class V2Widget : AppWidgetProvider() {
    companion object {
        private const val ACTION_TOGGLE = "app.v2open.widget.TOGGLE"

        /** Redraws every placed widget; cheap no-op when there is none. Off the main thread. */
        fun update(context: Context) {
            val app = context.applicationContext
            val manager = AppWidgetManager.getInstance(app)
            val ids = manager.getAppWidgetIds(ComponentName(app, V2Widget::class.java))
            if (ids.isEmpty()) return
            Thread({
                runCatching {
                    val content = Content.read(app)
                    for (id in ids) {
                        val widthDp = manager.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 110)
                        manager.updateAppWidget(id, views(app, content, widthDp))
                    }
                }
            }, "widget-update").start()
        }

        private class Content(val profile: String, val status: VpnStatus, val label: String, val rtl: Boolean) {
            companion object {
                fun read(context: Context): Content {
                    val settings = Tunnel.settings(context)
                    val language = settings.optString("language", "en").ifEmpty { "en" }
                    fun t(key: String) = Locales.string(context, key, language)
                    val status = VpnState.status.value
                    val profile = when {
                        status == VpnStatus.Started || status == VpnStatus.Starting -> Tunnel.profileName(context)
                        settings.optBoolean("smart_connect") -> t("smartConnect")
                        else -> Tunnel.selectedName(context)
                    }.ifEmpty { t("none") }
                    val label = when (status) {
                        VpnStatus.Started -> t("connected")
                        VpnStatus.Starting -> t("connecting")
                        else -> t("connect")
                    }
                    return Content(profile, status, label, language == "fa" || language == "ar")
                }
            }
        }

        private fun views(context: Context, content: Content, widthDp: Int): RemoteViews {
            val on = content.status == VpnStatus.Started
            val views = RemoteViews(context.packageName, if (content.rtl) R.layout.widget_connect_rtl else R.layout.widget_connect)
            val metrics = context.resources.displayMetrics
            val inner = ((widthDp - 28).coerceAtLeast(60) * metrics.density).toInt()
            views.setImageViewBitmap(R.id.widget_title, label(context, "V2OPEN", bold = true, sp = 18f, color = WHITE, maxWidth = inner))
            views.setImageViewBitmap(R.id.widget_profile, label(context, content.profile, bold = false, sp = 12f, color = MUTED, maxWidth = inner))
            views.setImageViewBitmap(
                R.id.widget_status,
                label(context, content.label, bold = true, sp = 14f, color = if (on) CYAN else WHITE, maxWidth = inner - (64 * metrics.density).toInt()),
            )
            views.setContentDescription(R.id.widget_status, content.label)
            views.setInt(R.id.widget_button, "setBackgroundResource", if (on) R.drawable.widget_button_on else R.drawable.widget_button_off)

            val open = PendingIntent.getActivity(
                context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
            )
            views.setOnClickPendingIntent(R.id.widget_root, open)
            // Without VPN consent the button opens the app, which asks for it and connects.
            val button = if (!Tunnel.running && VpnService.prepare(context) != null) {
                PendingIntent.getActivity(
                    context, 1,
                    Intent(context, MainActivity::class.java).setAction(MainActivity.ACTION_CONNECT),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                )
            } else {
                PendingIntent.getBroadcast(
                    context, 2,
                    Intent(context, V2Widget::class.java).setAction(ACTION_TOGGLE),
                    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                )
            }
            views.setOnClickPendingIntent(R.id.widget_button, button)
            return views
        }

        private const val WHITE = 0xFFFFFFFF.toInt()
        private const val MUTED = 0xFF94A3B8.toInt()
        private const val CYAN = 0xFF3EE0F5.toInt()

        /** One line of text in the app's fonts (Vazir for Persian / Arabic script, else Inter), ellipsized. */
        private fun label(context: Context, text: String, bold: Boolean, sp: Float, color: Int, maxWidth: Int): Bitmap {
            val arabic = text.any { it in '\u0600'..'\u06FF' }
            val font = when {
                arabic && bold -> R.font.vazir_bold
                arabic -> R.font.vazir_medium
                bold -> R.font.inter_bold
                else -> R.font.inter_medium
            }
            val metrics = context.resources.displayMetrics
            val paint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
                typeface = runCatching { ResourcesCompat.getFont(context, font) }.getOrNull()
                textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, sp, metrics)
                this.color = color
            }
            val shown = TextUtils.ellipsize(text, paint, maxWidth.coerceAtLeast(1).toFloat(), TextUtils.TruncateAt.END).toString()
            val fm = paint.fontMetricsInt
            val width = ceil(paint.measureText(shown)).toInt().coerceAtLeast(1)
            val bitmap = Bitmap.createBitmap(width, (fm.descent - fm.ascent).coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            bitmap.density = metrics.densityDpi
            Canvas(bitmap).drawText(shown, 0f, -fm.ascent.toFloat(), paint)
            return bitmap
        }
    }

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = update(context)

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: android.os.Bundle) = update(context)

    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == ACTION_TOGGLE) {
            val pending = goAsync()
            Thread({
                try {
                    Tunnel.toggle(context)?.let { error ->
                        android.os.Handler(android.os.Looper.getMainLooper()).post {
                            android.widget.Toast.makeText(context.applicationContext, Tunnel.localizeError(context, error), android.widget.Toast.LENGTH_LONG).show()
                        }
                    }
                } finally {
                    pending.finish()
                }
            }, "widget-toggle").start()
            return
        }
        super.onReceive(context, intent)
    }
}
