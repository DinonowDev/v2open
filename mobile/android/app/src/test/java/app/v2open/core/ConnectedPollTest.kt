package app.v2open.core

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** While connected the app polls the light `runtime` RPC and reads the whole `state` only now and then. */
class ConnectedPollTest {
    @Test fun runtimeOnlyBetweenFullRefreshes() {
        assertFalse(pollNeedsFullState(now = 1_000, lastFull = 0))
        assertFalse(pollNeedsFullState(now = FULL_REFRESH_MS - 1, lastFull = 0))
    }

    @Test fun fullStateOnceTheIntervalPassed() {
        assertTrue(pollNeedsFullState(now = FULL_REFRESH_MS, lastFull = 0))
        assertTrue(pollNeedsFullState(now = 5 * FULL_REFRESH_MS, lastFull = FULL_REFRESH_MS))
    }
}

/** Opening the app pings every config; a quick switch away and back does not ping again. */
class OpenPingTest {
    @Test fun firstOpenAlwaysPings() {
        assertTrue(autoPingDueOnOpen(lastRoundAt = 0, now = 1_700_000_000_000))
    }

    @Test fun quickReturnSkipsAndLaterReturnPings() {
        val last = 1_700_000_000_000
        assertFalse(autoPingDueOnOpen(last, last + 5_000))
        assertTrue(autoPingDueOnOpen(last, last + OPEN_PING_GAP_MS))
    }
}
