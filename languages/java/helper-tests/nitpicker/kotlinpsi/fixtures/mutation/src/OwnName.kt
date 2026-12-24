package sample.names

annotation class JvmName(val name: String = "")

@JvmName
fun bare() {}
