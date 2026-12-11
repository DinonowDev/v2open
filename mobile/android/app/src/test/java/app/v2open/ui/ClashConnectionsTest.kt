package app.v2open.ui

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

class ClashConnectionsTest {
    private fun conn(id: String, host: String, network: String, chains: List<String>, start: Long, down: Long, up: Long) =
        JSONObject().put("id", id).put("host", host).put("network", network).put("chains", JSONArray(chains))
            .put("start", start).put("download", down).put("upload", up)

    private val all = JSONArray()
        .put(conn("a", "example.com", "tcp", listOf("DIRECT"), 1, 500, 10))
        .put(conn("b", "video.example.com", "udp", listOf("proxy", "select"), 3, 100, 90))
        .put(conn("c", "api.example.org", "tcp", listOf("proxy"), 2, 900, 5))

    private fun ids(rows: List<JSONObject>) = rows.map { it.optString("id") }

    @Test fun sortsByStartDownloadUpload() {
        assertEquals(listOf("b", "c", "a"), ids(clashConnections(all, "", "all", "recent")))
        assertEquals(listOf("c", "a", "b"), ids(clashConnections(all, "", "all", "download")))
        assertEquals(listOf("b", "a", "c"), ids(clashConnections(all, "", "all", "upload")))
    }

    @Test fun filtersAndSearches() {
        assertEquals(listOf("a"), ids(clashConnections(all, "", "direct", "recent")))
        assertEquals(listOf("b", "c"), ids(clashConnections(all, "", "proxy", "recent")))
        assertEquals(listOf("b"), ids(clashConnections(all, "", "udp", "recent")))
        assertEquals(listOf("c", "a"), ids(clashConnections(all, "", "tcp", "recent")))
        assertEquals(listOf("b"), ids(clashConnections(all, " VIDEO ", "all", "recent")))
        assertEquals(listOf("b"), ids(clashConnections(all, "select", "all", "recent")))
    }
}
