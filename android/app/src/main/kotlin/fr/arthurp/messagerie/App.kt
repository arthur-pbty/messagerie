package fr.arthurp.messagerie

import android.app.Application
import android.net.ConnectivityManager
import android.net.Network

class App : Application() {
    lateinit var session: Session
        internal set

    override fun onCreate() {
        super.onCreate()
        session = Session(this, noBackupFilesDir, BuildConfig.SERVER).apply { open() }
        val networks = getSystemService(ConnectivityManager::class.java)
        networks.registerDefaultNetworkCallback(
            object : ConnectivityManager.NetworkCallback() {
                // Annoncé aussi à l'ouverture, où rien n'a changé.
                private var last: Network? = networks.activeNetwork

                override fun onAvailable(network: Network) {
                    if (network != last) session.networkChanged()
                    last = network
                }

                override fun onLost(network: Network) {
                    last = null
                }
            },
        )
    }
}
