package sample.clock

actual class Clock actual constructor() {
    actual fun nowMillis(): Long = System.currentTimeMillis()
}
