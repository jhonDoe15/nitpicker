@file:JvmName("Api")

package shop.api

import shop.api.internal.*
import shop.api.model.Order as Purchase

@Target(AnnotationTarget.CLASS, AnnotationTarget.FIELD)
annotation class Marked(val name: String = "", vararg val tags: String)

interface Store<K : Comparable<K>, V> : Reader<K, V>, java.io.Closeable {
  fun put(key: K, vararg values: V)
}

@Marked("quoted \"name\"\\path", tags = ["a", "b"])
@java.lang.Deprecated
class Repository<T : Any>(
  @field:Marked(name = "id") @param:Marked val id: Long,
  @Marked<String>(*arrayOf("x")) var note: String?,
) : Base<T>(id), Store<String, T> where T : CharSequence {
  override fun put(key: String, vararg values: T) {
    register(key, *values, count = values.size) { println("$key\t{}") }
    note = """first
      second   third"""
  }

  fun <E : Enum<E>, N> pick(first: E, second: Map<String, List<N>>?): N? = null

  override fun close() = Unit
}

fun plain() {}
