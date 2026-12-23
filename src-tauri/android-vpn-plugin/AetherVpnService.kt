package dev.aidever.aetherroute

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import java.io.File

class AetherVpnService : VpnService() {
    private var vpnInterface: ParcelFileDescriptor? = null
    private var mihomoProc: Process? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopTunnel()
            stopSelf()
            return START_NOT_STICKY
        }
        startForegroundNotification()
        startTunnel()
        return START_STICKY
    }

    private fun startForegroundNotification() {
        val channelId = "aether_route_vpn"
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val ch = NotificationChannel(
                channelId,
                "AetherRoute VPN",
                NotificationManager.IMPORTANCE_LOW
            )
            val nm = getSystemService(NotificationManager::class.java)
            nm?.createNotificationChannel(ch)
        }
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, channelId)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this)
        }
        val notif = builder
            .setContentTitle("AetherRoute")
            .setContentText("Mihomo 代理内核正在运行")
            .setSmallIcon(android.R.drawable.ic_lock_lock)
            .build()
        startForeground(1001, notif)
    }

    private fun startTunnel() {
        if (mihomoProc?.isAlive == true) return
        val builder = Builder()
            .setSession("AetherRoute")
            .setMtu(9000)
            .addAddress("172.19.0.1", 30)
            .addRoute("0.0.0.0", 0)
            .addDnsServer("172.19.0.2")
        try {
            builder.addDisallowedApplication(packageName)
        } catch (_: Exception) {}
        vpnInterface = builder.establish()

        val libMihomo = File(applicationInfo.nativeLibraryDir, "libmihomo.so")
        val runtimeDir = File(filesDir, "runtime").apply { mkdirs() }
        val configFile = File(runtimeDir, "config.yaml")
        if (!configFile.exists()) {
            configFile.writeText(
                "mixed-port: 7890\nmode: rule\nlog-level: info\nrules:\n  - MATCH,DIRECT\n"
            )
        }
        if (libMihomo.exists()) {
            mihomoProc = ProcessBuilder(
                libMihomo.absolutePath,
                "-d", runtimeDir.absolutePath,
                "-f", configFile.absolutePath
            ).redirectErrorStream(true).start()
        }
    }

    private fun stopTunnel() {
        try { mihomoProc?.destroy() } catch (_: Exception) {}
        mihomoProc = null
        try { vpnInterface?.close() } catch (_: Exception) {}
        vpnInterface = null
    }

    override fun onDestroy() {
        stopTunnel()
        super.onDestroy()
    }

    companion object {
        const val ACTION_STOP = "dev.aidever.aetherroute.STOP_VPN"
    }
}
