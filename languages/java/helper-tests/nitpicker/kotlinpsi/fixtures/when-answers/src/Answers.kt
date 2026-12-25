package shop

enum class Status { NEW, PAID, SHIPPED }

fun answers(status: Status): Boolean =
    when (status) {
        Status.NEW, Status.PAID -> true
        else -> (false)
    }

fun answersInBlocks(status: Status): Boolean {
    when (status) {
        Status.NEW, Status.PAID -> { return true }
        else -> return false
    }
}

fun answersPartly(status: Status): Boolean =
    when (status) {
        Status.NEW, Status.PAID -> true
        else -> status.name.isEmpty()
    }

fun answersOrFails(status: Status): Boolean =
    when (status) {
        Status.NEW, Status.PAID -> true
        Status.SHIPPED -> throw IllegalStateException()
        else -> error("unknown")
    }

fun answersWithIdleArms(status: Status): Boolean {
    when (status) {
        Status.NEW, Status.PAID -> return true
        else -> {}
    }
    return false
}

fun answersByCall(status: Status): Boolean =
    when (status) {
        Status.NEW, Status.PAID -> true
        else -> {
            println(status)
            false
        }
    }
