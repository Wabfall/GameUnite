package app.gameunite.android

import java.net.Inet6Address
import java.net.InetAddress
import org.junit.Assert.assertEquals
import org.junit.Test

class NetworksTest {
    private fun ip(text: String): InetAddress = InetAddress.getByName(text)

    @Test
    fun aBoxIsKnownByItsRouterAndItsDomain() {
        // The interface's number changes at every connection: it is left out.
        val router = Inet6Address.getByAddress(null, ip("fe80::1111").address, 7)
        assertEquals(
            listOf("gw4:192.168.1.1", "gw6:fe80:0:0:0:0:0:0:1111", "domain:home"),
            Networks.routers(listOf(ip("192.168.1.1"), router), "home")
        )
    }

    @Test
    fun aVpnHasNoRouter() {
        assertEquals(emptyList<String>(), Networks.routers(listOf(ip("0.0.0.0"), ip("::")), null))
        assertEquals(emptyList<String>(), Networks.routers(emptyList(), ""))
    }
}
