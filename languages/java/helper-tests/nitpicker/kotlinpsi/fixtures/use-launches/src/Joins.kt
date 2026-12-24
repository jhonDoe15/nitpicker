package shop

fun CoroutineScope.joined(file: File) {
  file.use { launch { it.read() }.join() }
  file.use { (launch { it.read() }).invokeOnCompletion { } }
  file.use { launch { it.read() }.isActive }
  file.use { launch { it.read() }.also { job -> job.join() } }
  file.use { if (ready) launch { it.read() }.join() }
  file.use { track(launch { it.read() }) }
  file.use { jobs.add(launch { it.read() }) }
  file.use { jobs.remove(launch { it.read() }) }
  file.use { joinAll(launch { it.read() }, launch { it.write() }) }
  file.use { awaitAll(async { it.read() }) }
  file.use { listOf(async { it.read() }, (async { it.write() })).awaitAll() }
  file.use {
    val jobs = mutableListOf(launch { it.read() })
    jobs.forEach { job -> job.join() }
  }
  file.use {
    val job = launch { it.read() }
    job.join()
  }
  file.use {
    val job = launch { it.read() }
    println(1)
    other.join()
  }
  file.use {
    early.join()
    val early = launch { it.read() }
    if (ready) early.join()
  }
  file.use {
    val job = launch { it.read() }
    ready && job.join()
    ready ?: job.join()
    job.join() + 1
    when (ready) { else -> job.join() }
    try { work() } catch (e: Exception) { job.join() }
  }
  file.use {
    val job = launch { it.read() }
    later { job.join() }
    val handler = { job.join() }
    fun nested() { job.join() }
  }
  file.use {
    val job = launch { it.read() }
    withContext(io) { cancelAndJoin(job) }
  }
  file.use {
    val job = launch { it.read() }
    for (each in listOf(job)) each.join()
  }
  file.use {
    val (job) = launch { it.read() }
    var kept: Job? = null
    kept = launch { it.read() }
    this.kept = launch { it.write() }
    items[0] = launch { it.read() }
    kept?.join()
  }
  file.use {
    jobs += launch { it.read() }
    jobs -= launch { it.read() }
    launch { it.read() } + 1
    all.jobs.add(launch { it.read() })
    all.jobs.joinAll()
  }
  file.use {
    pending.add(launch { it.read() })
    pending.forEach { each -> each.join() }
  }
  file.use { kit.listOf(launch { it.read() }) }
  file.use {
    lost = launch { it.read() }
  }
  file.use {
    val job = launch { it.read() }
    1 + job.join()
  }
  file.use {
    val job = launch { it.read() }
    ready && job.join()
  }
  file.use {
    val job = launch { it.read() }
    when (ready) { else -> job.join() }
  }
  file.use {
    val job = launch { it.read() }
    try { work() } catch (e: Exception) { job.join() }
  }
  file.use {
    if (ready) {
      val job = launch { it.read() }
      job.join()
    }
  }
  file.use {
    jobs().add(launch { it.read() })
  }
}
