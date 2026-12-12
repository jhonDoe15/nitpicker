package shop;

import lombok.NonNull;

class Checked {
  private String name;

  Checked(@NonNull String name) {
    this.name = name;
  }

  void rename(@NonNull String name) {
    this.name = name;
  }
}
