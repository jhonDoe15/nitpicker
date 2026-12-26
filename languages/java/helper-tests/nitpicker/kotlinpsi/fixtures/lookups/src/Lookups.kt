package shop

import org.koin.core.component.KoinComponent
import org.koin.core.component.inject
import shop.util.sleep as pause

open class Service(val repo: Repo = get(), val lazyRepo: Repo = lazy { get() }) : KoinComponent {
  val injected: Repo by inject()
  val created = Repo(1)
  val loaded = Repo.load
  val function = ::get
  val bound = koin::getOrNull

  constructor(name: String) : this(get(), get())

  fun find(name: String = get(), other: String) {
    getKoin().get<Repo>(name) { it }
    val (first, second) = pair()
    pause(1)
    val given = object : Repo(2) {
      override fun run() = get()
    }
  }
}

class Wired(@Named(get()) val first: Repo, @Named(get()) val second: Repo = Repo(1)) {
  fun pairs(items: List<Pair<Int, Int>>) = items.map { (left, right) -> left + right }
}

fun later() {
  Service::find
}

class Third : Service, Runnable {
  constructor(size: Int) : super(size = size, *rest)
}
