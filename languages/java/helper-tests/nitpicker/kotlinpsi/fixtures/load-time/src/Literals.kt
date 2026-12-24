package shop

object Fit1 {
  val made = none(emptyMap())
  fun none(value: Int) = source.a()
}

object Fit2 {
  val made = none(mapOf(1 to 2))
  fun none(value: Int) = source.a()
}

object Fit3 {
  val made = none(hashMapOf())
  fun none(value: Int) = source.a()
}

object Fit4 {
  val made = none(emptyList())
  fun none(value: Int) = source.a()
}

object Fit5 {
  val made = none(listOf())
  fun none(value: Int) = source.a()
}

object Fit6 {
  val made = none(arrayListOf())
  fun none(value: Int) = source.a()
}

object Fit7 {
  val made = none(emptySet())
  fun none(value: Int) = source.a()
}

object Fit8 {
  val made = none(setOf())
  fun none(value: Int) = source.a()
}

object Fit9 {
  val made = number(1)
  fun number(value: Number) = source.b()
}

object Fit10 {
  val made = number(1L)
  fun number(value: Number) = source.b()
}

object Fit11 {
  val made = number(1.5)
  fun number(value: Number) = source.b()
}

object Fit12 {
  val made = number(true)
  fun number(value: Number) = source.b()
}

object Fit13 {
  val made = chars("a")
  fun chars(value: CharSequence) = source.c()
}

object Fit14 {
  val made = chars(1)
  fun chars(value: CharSequence) = source.c()
}

object Fit15 {
  val made = items(listOf())
  fun items(value: Collection<Int>) = source.d()
}

object Fit16 {
  val made = items(setOf())
  fun items(value: Collection<Int>) = source.d()
}

object Fit17 {
  val made = items(mapOf())
  fun items(value: Collection<Int>) = source.d()
}

object Fit18 {
  val made = compared(true)
  fun compared(value: Comparable<Int>) = source.e()
}

object Fit19 {
  val made = compared("a")
  fun compared(value: Comparable<Int>) = source.e()
}

object Fit20 {
  val made = compared(listOf())
  fun compared(value: Comparable<Int>) = source.e()
}

object Fit21 {
  val made = changed(mutableListOf())
  fun changed(value: MutableCollection<Int>) = source.f()
}

object Fit22 {
  val made = changed(arrayListOf())
  fun changed(value: MutableCollection<Int>) = source.f()
}

object Fit23 {
  val made = changed(listOf())
  fun changed(value: MutableCollection<Int>) = source.f()
}

object Fit24 {
  val made = table(hashMapOf())
  fun table(value: MutableMap<Int, Int>) = source.g()
}

object Fit25 {
  val made = table(mapOf())
  fun table(value: MutableMap<Int, Int>) = source.g()
}
