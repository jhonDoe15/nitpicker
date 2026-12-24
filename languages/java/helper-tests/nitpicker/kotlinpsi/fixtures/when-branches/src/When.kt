package shop

fun load(read: () -> Unit, log: (Throwable) -> Unit) {
  try {
    read()
  } catch (failure: Exception) {
    when {
      failure.message == null -> log(failure)
      else -> throw failure
    }
  }
}

fun retry(read: () -> Unit) {
  try {
    read()
  } catch (failure: Exception) {
    when (failure) {
      is IllegalStateException -> throw failure
      else -> println(failure.message)
    }
  }
}

fun check(state: Int) {
  when (state) {
    1 -> println("one")
    else -> return
  }
}

fun open(state: Int): Boolean {
  when (state) {
    1, 2 -> return true
    else -> return false
  }
}

fun named(states: List<Int>) {
  states.forEach {
    when (it) {
      1 -> println("one")
      else -> return@forEach
    }
  }
}

fun known(state: String): Boolean =
  when (state) {
    "open" -> (true)
    else -> false
  }

fun mixed(state: Int): Boolean {
  when (state) {
    1 -> println("one")
    else -> return true
  }
  return false
}
