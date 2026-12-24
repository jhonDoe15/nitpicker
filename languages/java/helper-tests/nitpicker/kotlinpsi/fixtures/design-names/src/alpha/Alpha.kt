package alpha

class Alpha {
  fun name() = "alpha"
}

interface Named

fun make() = Alpha()

val shared = "shared"
