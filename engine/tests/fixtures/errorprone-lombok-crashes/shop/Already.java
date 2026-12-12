package shop;

import lombok.NonNull;

abstract class Already {
  private String name;

  void rename(@NonNull String name) {
    if (name == null) {
      throw new NullPointerException("name");
    }
    this.name = name;
  }

  void count(@NonNull int times) {
    System.out.println(name + times);
  }

  abstract void later(@NonNull String name);
}
