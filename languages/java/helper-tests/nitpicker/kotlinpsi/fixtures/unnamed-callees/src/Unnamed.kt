package shop

fun load(client: Client) {
  try {
    client.get()
  } catch (e: Exception) {
    factory()()
  }
  try {
    client.get()
  } catch (e: Exception) {
    factory()(e)
  }
}
