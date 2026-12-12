package shop;

import java.util.List;
import lombok.NonNull;
import lombok.val;

@SuppressWarnings("StringConcatToTextBlock")
class Hushed {
  private String name;

  void rename(@NonNull String name) {
    this.name = name;
  }

  @SuppressWarnings("AnnotationPosition")
  static int size(List<String> names) {
    val count = names.size();
    return count;
  }

  @SuppressWarnings("all")
  static int each(List<String> names) {
    int total = 0;
    for (val name : names) {
      total += name.length();
    }
    return total;
  }
}
