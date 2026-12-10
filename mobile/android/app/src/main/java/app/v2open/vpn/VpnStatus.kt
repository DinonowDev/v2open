package app.v2open.vpn

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/** Tunnel state shared between [BoxVpnService] and the UI model (same process). */
sealed interface VpnStatus {
    data object Stopped : VpnStatus
    data object Starting : VpnStatus
    data object Started : VpnStatus
    data class Failed(val message: String) : VpnStatus
}

object VpnState {
    private val mutable = MutableStateFlow<VpnStatus>(VpnStatus.Stopped)
    val status: StateFlow<VpnStatus> = mutable
    internal fun set(value: VpnStatus) { mutable.value = value }
}
