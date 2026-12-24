package calls

import tools.Kit
import tools.extend

open class Engine {
  val power = 1
  val handler: () -> Int = { 1 }

  fun start() = Engine()
  fun start(speed: Int) = Gear()
  fun start(speed: Int, turbo: Boolean = false, vararg gears: Gear) = Gear()
  fun shift(gear: Gear) = gear
  fun shift(gear: Lever) = gear
  fun shift(count: Int) = count
  fun shift(count: Double?) = count
  fun shift(text: String) = text
  fun shift(any: Any) = any
  fun hook(before: Int, block: (Int) -> Unit) {}
  fun String.inside() = this
}

class Gear {
  fun turn() {}
}

class Lever : Unknown()

class Racer : Engine() {
  fun race(gear: Gear, unknown: Mystery) {
    start()
    start(1)
    start(1, true)
    start(1, true, gear, gear)
    start(turbo = true, speed = 1)
    start(nothing = 1)
    start(1, speed = 2)
    start(1, true) { }
    start("a", "b", "c", "d")
    shift(gear)
    shift(Lever())
    shift(1)
    shift(1.0)
    shift("text")
    shift('c')
    shift(true)
    shift(unknown)
    shift(null)
    hook(1) { }
    hook(1, { })
    hook(before = 1, block = { })
    hook { }
    handler()
    power(1)
    missing()
    this.start()
    this.power()
    this.handler()
    this.missing()
    this.boost()
    this.shiftUp(1)
    gear.boost()
    unknown.start()
    "text".loud()
    1.loud()
    "text".loud(1)
    "text".boost()
    unknown.loud()
    gear.loud()
    missing().loud()
    power(1).inside()
    inside()
    (start())().turn()
    "text".hush()
    1.0.loud()
    true.loud()
    "text".extend()
    "text".secret()
    "text".twice()
    maybe().loud()
    boosted()
    (start())()
    start().start().start(1).turn()
    fun local() {}
    local()
    if (true) {
      turn()
    }
  }
}

fun Engine.boost() = start()

fun Engine.boosted() {
  boost()
  start()
  start("no")
  power()
  power
  boosted(1)
  topLevel()
  shiftless()
}

fun Mystery.reach() {
  start()
  power
}

fun Lever.pull() {
  start()
  power
}

fun String.loud() = this

fun String?.hush() = this

private fun String.secret() = this

fun String.twice() = 1

fun String.twice(times: Int = 1) = 2

fun maybe(): String? = null

fun topLevel() = Gear()

fun both() = 1

class both

class Outer {
  val outerField = 1

  fun outerCall() = 1

  class Nested {
    fun use() {
      outerCall()
      shared()
      outerField
      common
    }
  }

  inner class Inner {
    fun use() {
      outerCall()
      shared()
      outerField
      Outer()
      both()
      Kit()
      Contract()
      Tint()
      Clash()
      Holder()
      Tools()
    }
  }

  object Holder {
    val held = 1

    fun hold() = 1

    class Below {
      fun use() {
        hold()
        held
      }
    }
  }

  companion object {
    val common = 1

    fun shared() = 1
  }
}

interface Contract

object Tools

class Passing(value: Any) : Bare2({ topLevel() }) {
  constructor() : this({ topLevel() })
}

class Bare {
  class Kid(val size: Int)

  fun nothing() {
    Bare.Kid(1)
    Bare.kid()
    Bare.Kid
    Outer.shared()
    Outer.shared(1)
    Outer.Nested()
    Outer.Holder.hold()
    Outer.Holder.Below()
    Outer.Holder.held
    Outer.common
    Outer.nothing
    Outer.Holder
    Outer.Nested
    Kit.make().turn()
    Outer.Nope()
    Clash.Same()
    tools.Kit()
    Tint.RED
    Tint.RED.name
    Tint.valueOf("RED")
  }
}

class Clash {
  class Same

  companion object {
    fun Same(size: Int) = 1
  }
}

enum class Tint {
  RED;

  fun describe() = name + ordinal
}

open class Loop : Loop()

fun Loop.spin() {
  round()
}
