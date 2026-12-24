package passes

class Index(val size: Int) {
    fun knows(name: String): Boolean = name.length < size
}

interface Clock {
    fun isPast(time: Long): Boolean
}

open class Money(private val cents: Long) {
    fun isZero(): Boolean = cents == 0L

    override fun equals(other: Any?): Boolean = other is Money && other.cents == cents

    override fun hashCode(): Int = cents.hashCode()
}

class Fee(cents: Long) : Money(cents) {
    fun isWaived(): Boolean = isZero()
}

data class Address(val country: String) {
    fun isLocal(): Boolean = country == "nl"
}

@JvmInline
value class Cents(val amount: Long) {
    fun isZero(): Boolean = amount == 0L
}

class Ctx(val index: Index, val clock: Clock, var next: Index, val spare: Index?) {
    val price = Money(1)
    val fee = Fee(2)
    val address = Address("nl")
    val name = "main"
    val cents = Cents(3)
    val current: Index get() = next
    val late: Index by lazy { next }

    fun ready(): Boolean = index.knows(name)
}

fun asks(ctx: Ctx): Boolean = ctx.index.knows("a") && (ctx.clock).isPast(1) && ctx.name.isEmpty()

fun Ctx.asksOwn(): Boolean = index.knows("a") && clock.isPast(1) && name.isEmpty()

fun replaced(ctx: Ctx): Boolean = ctx.next.knows("a") && ctx.index.knows("a")

fun values(ctx: Ctx): Boolean =
    ctx.price.isZero() && ctx.fee.isWaived() && ctx.address.isLocal() && ctx.name.isEmpty()

fun compared(ctx: Ctx, index: Index): Boolean =
    ctx.index == index && ctx.clock.equals(null) && ctx.spare?.knows("a") == true

fun inspected(ctx: Ctx): Boolean = ctx.index.size > 1 && ctx.index.knows("a")

fun asserted(ctx: Ctx): Boolean = ctx.spare!!.knows("a") && ctx.name.isEmpty()

fun computed(ctx: Ctx): Boolean = ctx.current.knows("a") && ctx.late.knows("a") && ctx.cents.isZero()
