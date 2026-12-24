class Rootless

val rootless = 1

fun rootless() = Local()

class Local {
  fun reach(near: Rootless) {}
}
