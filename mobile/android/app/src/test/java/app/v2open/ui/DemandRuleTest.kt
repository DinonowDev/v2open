package app.v2open.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class DemandRuleTest {
    @Test fun parsesTheMacRuleLines() {
        assertEquals(DemandRule("wifi", listOf("home", "office"), "disconnect"), DemandRule.parse("wifi, home|office , disconnect"))
        assertEquals(DemandRule("any", emptyList(), "connect"), DemandRule.parse(",*,"))
        assertEquals(DemandRule("cellular", emptyList(), "ignore"), DemandRule.parse("cellular,,ignore"))
        assertNull(DemandRule.parse("wifi,home"))
    }

    @Test fun writesWhatTheCoreReads() {
        val rules = listOf(DemandRule("wifi", listOf("home"), "disconnect"), DemandRule("any", emptyList(), "connect"))
        val text = DemandRule.join(rules)
        assertEquals("wifi,home,disconnect\nany,*,connect", text)
        assertEquals(rules, DemandRule.parseAll(text + "\n\nbroken"))
    }
}
