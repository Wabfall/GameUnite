package app.gameunite.android

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.NetworkCapabilities
import java.net.Inet4Address
import java.net.InetAddress

/**
 * What tells one house from another without any question to the player: the name of the Wi-Fi
 * needs the location permission, and Android hides the router's hardware address from apps.
 */
object Networks {
    /** `routers` as `crates/gu-app/src/network.rs` reads them. */
    @Suppress("DEPRECATION")
    fun around(context: Context, source: String): Map<String, Any> {
        val manager = context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
        // Not only the active one: a VPN may lead to some addresses and leave the others.
        for (network in manager.allNetworks) {
            val link = manager.getLinkProperties(network) ?: continue
            if (link.linkAddresses.none { it.address.hostAddress == source }) continue
            val vpn = manager.getNetworkCapabilities(network)
                ?.hasTransport(NetworkCapabilities.TRANSPORT_VPN) == true
            return mapOf("tunnel" to vpn, "routers" to routers(gateways(link), link.domains))
        }
        return mapOf("tunnel" to false, "routers" to emptyList<String>())
    }

    private fun gateways(link: LinkProperties): List<InetAddress> =
        link.routes.filter { it.isDefaultRoute }.mapNotNull { it.gateway }

    fun routers(gateways: List<InetAddress>, domains: String?): List<String> {
        val found = gateways.filterNot { it.isAnyLocalAddress }.map {
            val address = it.hostAddress.orEmpty().substringBefore('%')
            if (it is Inet4Address) "gw4:$address" else "gw6:$address"
        }
        return (found + listOfNotNull(domains?.takeIf { it.isNotBlank() }?.let { "domain:$it" })).distinct()
    }
}
