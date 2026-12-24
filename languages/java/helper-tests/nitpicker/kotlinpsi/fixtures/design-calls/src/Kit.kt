package tools

import calls.Gear

class Kit {
  companion object {
    fun make() = Gear()
  }
}

fun String.extend() = this
