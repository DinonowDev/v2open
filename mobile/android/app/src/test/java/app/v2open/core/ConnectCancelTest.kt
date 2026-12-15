package app.v2open.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ConnectCancelTest {
    @Test fun currentConnectStarts() {
        assertEquals(PlanOutcome.Start, planOutcome(connecting = true, gen = 3, currentGen = 3))
    }

    @Test fun cancelledConnectStopsItsHelpers() {
        // Cancel or timeout: `connecting` is false and the generation moved on.
        assertEquals(PlanOutcome.StopHelpers, planOutcome(connecting = false, gen = 3, currentGen = 4))
    }

    @Test fun olderBuildLeavesANewerConnectAlone() {
        // Cancel, then Connect again before the first build returned: the first must not start,
        // and must not send `disconnect`, which would kill the new build's helpers.
        assertEquals(PlanOutcome.Ignore, planOutcome(connecting = true, gen = 3, currentGen = 5))
    }

    @Test fun timeoutsAreBounded() {
        assertTrue(PLAN_TIMEOUT_MS in 10_000L..120_000L)
    }
}
