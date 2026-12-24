package shop

class Advice(private val log: Log) {
  @ExceptionHandler(IllegalStateException::class)
  fun handle(failure: IllegalStateException, request: Request): String {
    val text = failure.message
    val whole = "failed: ${failure.message}" + (text ?: "none")
    val same = (failure.cause.message.length.toString())
    val other: String
    other = failure.message
    log.warn("text $whole", failure)
    log.warn(failure.message + text)
    respond(failure.causes().first)
    request.failure
    failure()
    unknown
    Holder(failure.message)
    object : Runnable {
      val kept = failure

      override fun run() {
        print(failure)
      }
    }
    for (item in failure.items) print(item)
    return "x"
  }

  @ExceptionHandler
  fun short(failure: Exception) = failure.message

  @ExceptionHandler
  external fun missing(failure: Exception): String

  @Deprecated("old")
  fun plain(failure: Exception) = failure.message
}
