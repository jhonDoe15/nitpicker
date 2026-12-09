package shop;

import lombok.Builder;

@Builder
class Imported {
  private int count;

  @lombok.Singular private java.util.List<String> names;
}
