package old;

import lombok.Builder;

class Made {
  private final String name;

  Made(String name) {
    this.name = name;
  }

  @Builder
  static Made make(@lombok.NonNull String name) {
    return new Made(name);
  }

  String name() {
    return name;
  }
}
