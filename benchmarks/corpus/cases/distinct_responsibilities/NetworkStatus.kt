package sample.network

fun statusLabel(isConnected: Boolean): String =
    if (isConnected) "Conectado" else "Sin conexión"
