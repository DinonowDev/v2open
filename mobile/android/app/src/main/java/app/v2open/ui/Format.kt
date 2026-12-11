package app.v2open.ui

import java.text.DateFormat
import java.util.Date
import java.util.Locale

/** Ports of Shared/ViewFormatting.swift. */
fun protocolBadge(proto: String): String = when (proto.lowercase()) {
    "openvpn", "ovpn" -> "OVPN"
    "wireguard" -> "WG"
    else -> proto.uppercase().take(4)
}

fun familyLabel(family: String): String = when (family.lowercase()) {
    "v2ray" -> "V2Ray"
    "openvpn" -> "OpenVPN"
    "wireguard" -> "WireGuard"
    "npv" -> "NPV"
    "ssh" -> "SSH"
    "dnstt" -> "DNSTT"
    else -> family.uppercase()
}

private val units = listOf("B", "KB", "MB", "GB", "TB")

fun formatBytes(bytes: Long): String {
    if (bytes <= 0) return "0 B"
    var value = bytes.toDouble()
    var unit = 0
    while (value >= 1024 && unit < units.lastIndex) { value /= 1024; unit++ }
    return if (unit == 0) "$bytes B" else String.format(Locale.US, if (value >= 100) "%.0f %s" else "%.1f %s", value, units[unit])
}

/** Same as the Mac `formatBps`: decimal units, so both apps show the same speed. ASCII digits always. */
fun formatBps(bytesPerSecond: Long): String = when {
    bytesPerSecond <= 0 -> "—"
    bytesPerSecond >= 1_000_000 -> String.format(Locale.US, "%.1f MB/s", bytesPerSecond / 1_000_000.0)
    bytesPerSecond >= 1_000 -> String.format(Locale.US, "%.0f KB/s", bytesPerSecond / 1_000.0)
    else -> "$bytesPerSecond B/s"
}

fun formatElapsed(seconds: Long): String {
    val s = maxOf(0, seconds)
    return String.format(Locale.US, "%02d:%02d:%02d", s / 3600, (s % 3600) / 60, s % 60)
}

/** Wrapped in a left-to-right isolate so "12/10/26, 6:46 PM" keeps its order inside RTL text. */
fun shortDateTime(unixSeconds: Long): String =
    "\u2066" + DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date(unixSeconds * 1000)) + "\u2069"

/** Like the Mac's fa_IR formatter: Persian (solar Hijri) calendar in Persian, Gregorian otherwise. */
fun formatDateTime(language: String, epochSeconds: Long): String {
    val locale = if (language == "fa") android.icu.util.ULocale("fa_IR@calendar=persian") else android.icu.util.ULocale.US
    return android.icu.text.DateFormat.getDateTimeInstance(android.icu.text.DateFormat.MEDIUM, android.icu.text.DateFormat.SHORT, locale).format(Date(epochSeconds * 1000))
}
