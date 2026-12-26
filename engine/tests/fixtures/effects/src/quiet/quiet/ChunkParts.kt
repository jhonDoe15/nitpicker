package quiet

import org.springframework.jdbc.core.namedparam.NamedParameterJdbcOperations

interface RowRepository : org.springframework.data.repository.Repository<Any, String> {
    fun findByIdIn(ids: Collection<String>): List<String>
}

class Row(private val id: String) {
    fun id(): String = id
}

/** Parts of a list in inlined Kotlin callbacks, which the compiler turns into loops. */
class ChunkParts(private val jdbc: NamedParameterJdbcOperations, private val rows: RowRepository) {
    fun mapPerChunk(ids: List<String>) {
        ids.chunked(500).forEach { jdbc.queryForList("s", mapOf("ids" to it), String::class.java) }
    }

    fun changedPerChunk(cs: List<Row>) {
        cs.chunked(500).forEach { part -> rows.findByIdIn(part.map { it.id() }) }
    }

    fun changedInMap(cs: List<Row>) {
        cs.chunked(500).forEach { part ->
            val ids = part.map { it.id() }
            jdbc.queryForList("s", mapOf("ids" to ids), String::class.java)
        }
    }

    fun forChanged(cs: List<Row>) {
        for (part in cs.chunked(500)) {
            rows.findByIdIn(part.map { it.id() })
        }
    }

    fun forChangedInMap(cs: List<Row>) {
        for (part in cs.chunked(500)) {
            jdbc.queryForList("s", mapOf("ids" to part.map { it.id() }, "kind" to "old"), String::class.java)
        }
    }

    fun filteredPerChunk(ids: List<String>) {
        ids.chunked(500).forEach { part -> rows.findByIdIn(part.filter { it.isNotEmpty() }) }
    }

    fun firstOfChunk(ids: List<String>) {
        ids.chunked(500).forEach { jdbc.queryForList("s", mapOf("id" to it.first()), String::class.java) }
    }

    fun eachOfChunk(ids: List<String>) {
        ids.chunked(500).forEach { part ->
            part.forEach { jdbc.queryForList("s", mapOf("id" to it), String::class.java) }
        }
    }

    fun listOfOne(ids: List<String>) {
        ids.forEach { rows.findByIdIn(listOf(it)) }
    }

    fun listOfOneInMap(ids: List<String>) {
        ids.forEach { jdbc.queryForList("s", mapOf("ids" to listOf(it)), String::class.java) }
    }

    fun listPerItem(cs: List<Row>, tags: List<Row>) {
        cs.forEach { row ->
            jdbc.queryForList("s", mapOf("id" to row.id(), "tags" to tags.map { it.id() }), String::class.java)
        }
    }

    fun oneIdMapped(ids: List<String>) {
        ids.forEach { id -> rows.findByIdIn(listOf(id).map { it.trim() }) }
    }
}
