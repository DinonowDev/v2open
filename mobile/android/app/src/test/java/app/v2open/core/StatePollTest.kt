package app.v2open.core

import org.json.JSONObject
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Test

/** The state poll keeps the same `groups` instance while nothing in it changed (Configs list cache key). */
class StatePollTest {
    private fun state(remark: String) = JSONObject("""{"groups":[{"id":"g","profiles":[{"id":"p","remark":"$remark"}]}]}""")

    @Test fun unchangedGroupsKeepTheSameInstance() {
        val first = state("a")
        val memo = reuseUnchangedGroups(first, null)
        val second = state("a")
        reuseUnchangedGroups(second, memo)
        assertSame(first.getJSONArray("groups"), second.getJSONArray("groups"))
    }

    @Test fun changedGroupsAreTakenAsNew() {
        val first = state("a")
        val memo = reuseUnchangedGroups(first, null)
        val second = state("b")
        val next = reuseUnchangedGroups(second, memo)
        assertNotSame(first.getJSONArray("groups"), second.getJSONArray("groups"))
        assertSame(second.getJSONArray("groups"), next!!.second)
    }

    @Test fun stateWithoutGroupsKeepsTheMemo() {
        val memo = reuseUnchangedGroups(state("a"), null)
        assertSame(memo, reuseUnchangedGroups(JSONObject("{}"), memo))
    }
}
