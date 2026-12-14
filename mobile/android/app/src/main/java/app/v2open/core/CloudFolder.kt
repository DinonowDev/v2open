package app.v2open.core

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import org.json.JSONObject
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Android's take on the Mac's iCloud backup (`CloudSync`): backups go to a folder the user picks
 * with the system picker, so Google Drive, Dropbox, Nextcloud or the phone itself all work.
 *
 * - **Back up now** writes `V2Open-backup-<time>.json` (the core's `backup_payload`, the same shape
 *   as an exported backup, so Settings → Backup → Import also reads it).
 * - **Auto sync** overwrites `V2Open-latest.json` when the app is left, at most every 45 s (the
 *   Mac's `kick`).
 * - **Restore** hands the file to the core's `restore_file`.
 *
 * The folder is a device choice, so it lives in this phone's preferences, not in the core settings.
 */
object CloudFolder {
    const val LATEST = "V2Open-latest.json"
    private const val PREFIX = "V2Open-"
    private const val PREFS = "cloud"
    private const val THROTTLE_MS = 45_000L

    data class Item(val uri: Uri, val name: String, val modified: Long, val latest: Boolean)

    fun folder(context: Context): Uri? =
        prefs(context).getString("folder", null)?.let(Uri::parse)?.takeIf { uri ->
            // The grant can be revoked from Android's settings or by uninstalling the provider.
            context.contentResolver.persistedUriPermissions.any { it.uri == uri && it.isWritePermission }
        }

    fun autoSync(context: Context): Boolean = prefs(context).getBoolean("auto", false)

    fun setAutoSync(context: Context, on: Boolean) = prefs(context).edit().putBoolean("auto", on).apply()

    /** Keeps the picker's grant across restarts and drops the previous folder's. */
    fun choose(context: Context, tree: Uri) {
        val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        val resolver = context.contentResolver
        resolver.takePersistableUriPermission(tree, flags)
        prefs(context).getString("folder", null)?.let(Uri::parse)?.takeIf { it != tree }?.let {
            runCatching { resolver.releasePersistableUriPermission(it, flags) }
        }
        prefs(context).edit().putString("folder", tree.toString()).putLong("last_sync", 0).apply()
    }

    /** The folder's name as its provider shows it ("Backups", "My Drive", …). */
    fun folderName(context: Context, tree: Uri): String {
        val doc = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))
        return runCatching {
            context.contentResolver.query(doc, arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) c.getString(0) else null
            }
        }.getOrNull() ?: tree.lastPathSegment.orEmpty()
    }

    /** V2Open backups in the folder, newest first. Blocking: call off the main thread. */
    fun list(context: Context, tree: Uri): List<Item> {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))
        val columns = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_LAST_MODIFIED,
        )
        val items = mutableListOf<Item>()
        context.contentResolver.query(children, columns, null, null, null)?.use { c ->
            while (c.moveToNext()) {
                val name = c.getString(1) ?: continue
                if (!isBackupName(name)) continue
                items += Item(DocumentsContract.buildDocumentUriUsingTree(tree, c.getString(0)), name, c.getLong(2), name == LATEST)
            }
        }
        return sortItems(items)
    }

    /** Writes the current backup as a new dated file. Blocking. */
    fun backupNow(context: Context, tree: Uri, now: Date = Date()): Boolean = write(context, tree, datedName(now), replace = false)

    /** Auto sync, when the app is left: overwrites [LATEST] if on and not done in the last 45 s. Blocking. */
    fun syncIfDue(context: Context) {
        if (!autoSync(context)) return
        val tree = folder(context) ?: return
        val prefs = prefs(context)
        val now = System.currentTimeMillis()
        if (now - prefs.getLong("last_sync", 0) < THROTTLE_MS) return
        if (write(context, tree, LATEST, replace = true)) prefs.edit().putLong("last_sync", now).apply()
    }

    /** Restores a backup file through the core (`restore_file`). Blocking; returns the core's error or null. */
    fun restore(context: Context, item: Uri): String? {
        val temp = File(context.cacheDir, "cloud-restore.json")
        return try {
            val bytes = context.contentResolver.openInputStream(item)?.use { it.readCapped() } ?: return "failed"
            temp.writeBytes(bytes)
            val reply = V2Core.rpc("restore_file", JSONObject().put("path", temp.path))
            if (reply.optBoolean("ok")) null else reply.optString("error", "failed")
        } catch (e: Exception) {
            e.message ?: "failed"
        } finally {
            temp.delete()
        }
    }

    fun delete(context: Context, item: Uri): Boolean =
        runCatching { DocumentsContract.deleteDocument(context.contentResolver, item) }.getOrDefault(false)

    /** Files V2Open wrote: `V2Open-latest.json` and `V2Open-backup-*.json`. */
    fun isBackupName(name: String): Boolean = name == LATEST || (name.startsWith("${PREFIX}backup-") && name.endsWith(".json"))

    /** `V2Open-backup-20261211-1905.json` (ASCII digits in every locale, sorts by time). */
    fun datedName(now: Date): String = "${PREFIX}backup-${SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(now)}.json"

    /** Newest first; the auto-sync file stays on top so it is easy to find. */
    fun sortItems(items: List<Item>): List<Item> = newestFirst(items, { it.latest }, { it.modified })

    fun <T> newestFirst(items: List<T>, latest: (T) -> Boolean, modified: (T) -> Long): List<T> =
        items.sortedWith(compareByDescending<T> { latest(it) }.thenByDescending { modified(it) })

    private fun write(context: Context, tree: Uri, name: String, replace: Boolean): Boolean = runCatching {
        val reply = V2Core.rpc("backup_payload")
        if (!reply.optBoolean("ok")) return false
        val text = reply.optJSONObject("data")?.toString(2) ?: return false
        val existing = if (replace) list(context, tree).firstOrNull { it.name == name }?.uri else null
        val parent = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))
        val target = existing ?: DocumentsContract.createDocument(context.contentResolver, parent, "application/json", name) ?: return false
        // "wt" truncates, so a shorter backup never leaves the end of an older one behind.
        context.contentResolver.openOutputStream(target, "wt")?.use { it.write(text.toByteArray()) } ?: return false
        true
    }.getOrDefault(false)

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
}
