package shop;

import java.io.StringReader;
import java.util.List;
import lombok.val;

public class Locals {
  static int quiet(List<String> names) {
    @SuppressWarnings("unused") val unused = names.size();
    final val count = names.size();
    @Deprecated final val marked = names.size();
    final @Deprecated val after = names.size();
    return count + marked + after;
  }

  static int loops(List<String> names) {
    int length = 0;
    for (final val name : names) {
      length += name.length();
    }
    for (@SuppressWarnings("unused") val skipped : names) {
      length++;
    }
    return length;
  }

  static int resources(String text) throws Exception {
    try (final val reader = new StringReader(text)) {
      return reader.read();
    }
  }

  private Locals() {}
}
