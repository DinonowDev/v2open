package app.v2open.ui

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

/** Each config is its own lazy item on the Configs page; duplicate keys would crash the list. */
class ConfigRowKeysTest {
    private fun p(id: String) = JSONObject().put("id", id)

    @Test fun keysFollowGroupAndConfigIds() {
        assertEquals(listOf("p:g:a", "p:g:b"), rowKeys("g", listOf(p("a"), p("b"))))
    }

    @Test fun repeatedOrMissingIdsStayUnique() {
        val keys = rowKeys("g", listOf(p("a"), p("a"), p(""), p("")))
        assertEquals(listOf("p:g:a", "p:g:#1", "p:g:#2", "p:g:#3"), keys)
        assertEquals(keys.size, keys.toSet().size)
    }
}
