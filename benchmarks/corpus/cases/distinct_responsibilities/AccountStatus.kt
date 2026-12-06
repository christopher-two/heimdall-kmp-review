package sample.account

fun statusLabel(isEnabled: Boolean): String =
    if (isEnabled) "Cuenta activa" else "Cuenta desactivada"
