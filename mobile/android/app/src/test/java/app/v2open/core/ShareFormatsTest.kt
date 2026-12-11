package app.v2open.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ShareFormatsTest {
    @Test fun linkTextNormalizesHiddifyAndSub() {
        assertEquals("hiddify://import/https://example.com/sub#Name", ImportLinks.linkText("hiddify://import/https://example.com/sub#Name"))
        assertEquals("sub://ZXhhbXBsZQ", ImportLinks.linkText("sub:/ZXhhbXBsZQ"))
        assertEquals("vless://00000000-0000-0000-0000-000000000000@example.com:443#Demo", ImportLinks.linkText("vless://00000000-0000-0000-0000-000000000000@example.com:443#Demo"))
    }

    @Test fun payloadPrefersV2openText() {
        assertEquals("vless://x", ImportLinks.payload("v2open://import?text=vless%3A%2F%2Fx", "vless://x"))
        assertEquals("v2open://import", ImportLinks.payload("v2open://import", null))
        assertTrue("vless" in ImportLinks.schemes && "naive+https" in ImportLinks.schemes)
    }

    @Test fun clashYamlQuotesAndPicksType() {
        val ss = JSONObject().put("remark", "a: \"b\"").put("protocol", "ss").put("address", "example.com").put("port", 8388).put("method", "chacha20-ietf-poly1305").put("password", "p#w")
        assertEquals(
            "proxies:\n  - name: \"a: \\\"b\\\"\"\n    type: ss\n    server: \"example.com\"\n    port: 8388\n    cipher: \"chacha20-ietf-poly1305\"\n    password: \"p#w\"",
            ClashYaml.make(ss),
        )
        val vless = JSONObject().put("protocol", "vless").put("address", "example.com").put("port", 443).put("uuid", "u").put("tls", "tls")
        assertTrue(ClashYaml.make(vless).contains("    type: vless\n") && ClashYaml.make(vless).contains("tls: true") && ClashYaml.make(vless).contains("network: \"tcp\""))
        val trojan = JSONObject().put("protocol", "trojan").put("address", "example.com").put("port", 443).put("uuid", "secret")
        assertTrue(ClashYaml.make(trojan).contains("password: \"secret\"") && ClashYaml.make(trojan).contains("sni: \"example.com\""))
    }
}
