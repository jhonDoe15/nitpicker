package p;

class Item {
  @Override
  public boolean equals(Object other) {
    return other instanceof Item;
  }

  @Override
  public int hashCode() {
    return 0;
  }
}
