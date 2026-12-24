package shop

fun check(client: Client) {
  try {
    client.get()
  } catch (e: Exception) {
    factory()() { print(1) }
  }
}
