import kotlinx.serialization.Serializable

/** Holds a pair. */
@Serializable
data class Pairing(val first: Int, var second: Int, third: Int = 3)

@JvmInline
value class Wrapped(val value: Int)

inline class Older(val value: Int)

annotation class Marker

class Empty

interface Shape {
    val sides: Int

    fun draw()
}

enum class Mode {
    FAST,
    SLOW {
        override fun speed() = 1
    }, ;

    open fun speed() = 2
}

object Single {
    fun only() = Unit
}

abstract class Outer(first: Int) {
    val early = first

    fun before() {}

    init {
        println(early)
    }

    class Nested {
        constructor(limit: Int) {
            println(limit)
        }

        fun inside() {}

        inner class Deeper {
            fun deepest() {}
        }
    }

    companion object {
        @JvmStatic
        fun create(): Outer? = null

        fun plain() = 1
    }

    typealias Held = String

    fun after() {}

    abstract fun missing()
}

class Named {
    companion object Factory {
        @JvmStatic
        fun build() = Named()
    }
}
