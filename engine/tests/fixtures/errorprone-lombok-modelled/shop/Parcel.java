package shop;

import lombok.NonNull;

public class Parcel extends Base {
  private final String label;

  public Parcel(@NonNull String label) {
    super(label == null ? "none" : label);
    this.label = label == null ? "none" : label;
  }

  public boolean empty(@NonNull String text) {
    try {
      if (text == null) {
        throw new IllegalArgumentException();
      }
      return text == null;
    } finally {
      text.length();
    }
  }
}

class Base {
  Base(String name) {}
}
