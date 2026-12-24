package shop

class Single private constructor(val name: String, val size: Int = source.a()) {
  val field = source.b()

  constructor(size: Int) : this("a", size) {
    source.c()
  }

  constructor(size: Long) : this(1) {
    source.d()
  }

  constructor(flag: Boolean) : this(2L) {
    source.e()
  }

  companion object {
    val first = Single(1L)
    val made = create("a")
    val other = create(1)
    val empty = create()
    val away = Other()
    val far = other.Single(1)
    val own = this.Single("b")
    val later = { Single("c") }
    val lazily by lazy { Single("d") }
    val nested = object : Runnable {
      val inner = Single("e")
    }
    init {
      create("b")
    }

    fun create(name: String) = Single(name)

    fun create(): Single {
      fun inner() = Single("f")
      return inner()
    }

    fun unused() = Single(true)
  }
}

class Never {
  val field = source.f()

  constructor(size: Int) {
    source.g()
  }

  companion object {
    fun create() = Never()
  }
}

class Chained {
  constructor(size: Int) {
    source.h()
  }

  constructor(name: String) : this(1) {
    source.i()
  }

  constructor(name: Long) : super() {
    source.j()
  }

  constructor(name: Boolean, size: Int) : this(1, 2) {
    source.k()
  }

  companion object {
    val one = Chained("a")
  }
}

class Primary(val name: String) {
  constructor(first: Any) : this("a") {
    source.l()
  }

  companion object {
    val one = Primary("a")
  }
}

enum class Level(val size: Int) {
  LOW(source.m()) {
    val inner = source.n()
  },
  HIGH(2);

  val field = source.o()

  constructor() : this(1) {
    source.p()
  }

  fun create() = source.q()
}

enum class Kind {
  A,
  B { fun x() = 1 };

  val field = source.r()
}
