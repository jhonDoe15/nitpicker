package app

import alpha.Alpha
import alpha.Alpha as First
import alpha.make
import alpha.shared
import alpha.missing
import beta.*
import gamma.*
import Rootless
import rootless

class Outer<T> {
  class Inner {
    class Deep
    fun back(outer: Outer<Int>, inner: Inner, deep: Deep) {}
  }

  fun <R> generic(
      value: T,
      other: R,
      known: Alpha,
      renamed: First?,
      nested: Inner.Deep,
      gone: Inner.Gone,
      same: Neighbour,
      star: Beta,
      both: Twin,
      nowhere: Nowhere,
      full: alpha.Alpha,
      fullMissing: alpha.Missing,
      function: (Int) -> Unit,
      generic: List<List<Int>>,
      arrow: Map<(Int) -> Int, Int>,
      doubled: Alpha??,
      rootless: Rootless,
      twice: Repeated,
      vararg rest: Int,
  ) = value

  fun two(value: Pair<T, T>): T = value.first
}

class Heir : Outer<Int>(), Neighbour, alpha.Named, Unknown

class Visitor {
  fun visit() {
    val a = make()
    val b = shared
    val c = betaOnly
    val d = twinValue
    val e = betaFunction()
    val f = twinFunction()
    val g = missing
    val h = rootless
    val i = rootless()
    val j = nothing
    val k = secret
    val l = duplicate
    val m = hiddenBeta()
    a.name()
    b.length
    d.name()
    f.name()
    g.name()
    h.name()
    i.name()
    i.reach(1)
    j.name()
    k.name()
    l.name()
    m.name()
    c.name()
    e.name()
  }
}
