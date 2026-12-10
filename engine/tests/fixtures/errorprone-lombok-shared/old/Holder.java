package old;

class Holder {
  @lombok.experimental.UtilityClass
  class Tools {
    int twice(int value) {
      return value * 2;
    }
  }
}
