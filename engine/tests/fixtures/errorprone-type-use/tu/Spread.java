package tu;

import tu.marks.Tag;

public class Spread {
  void spread(String path, Object @Tag("v") ... params) {}

  void spread(Object @Tag("v") [] params, String path, int port) {}
}
