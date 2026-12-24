package shop

object Lambdas {
  val runs = run { source.a() }
  val labeled = run l@{ source.b() }
  val marked = run @Marked { source.c() }
  val inParentheses = run(({ source.d() }))
  val argument = run({ source.e() })
  val stored = { source.f() }
  val lazily = lazy { source.g() }
  val mapped = listOf(1).map { source.h() }
  val sequenced = listOf(1).asSequence().map { source.i() }
  val constructed = object : Parent({ source.j() }) {}
  val literal = object : Parent() {
    val inner = source.k()
  }
  val called = items.let { it.map { source.l() } }
}
