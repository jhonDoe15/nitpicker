package shop;

@lombok.Builder
class Qualified {
  private int count;

  @lombok.Builder.Default private int size = 1;
}
