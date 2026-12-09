package nitpicker.effects.kinds;

/**
 * Prints the rows of the Java pass's kind table as the JSON the engine reads (src/java/effects/kinds/kinds.json), in
 * table order. Compile it next to the pass (languages/java/gradle/effects) and run it to regenerate the file.
 */
public final class KindRows {
  private KindRows() {}

  public static void main(String[] args) {
    StringBuilder out = new StringBuilder("[\n");
    for (KindTable.Entry entry : KindTable.ENTRIES) {
      out.append(out.length() > 2 ? ",\n" : "").append("  {\"type\": ").append(quote(entry.type()))
          .append(", \"kind\": ").append(quote(entry.kind()))
          .append(", \"include\": ").append(entry.include() == null ? "null" : quote(entry.include().pattern()))
          .append(", \"exclude\": ").append(entry.exclude() == null ? "null" : quote(entry.exclude().pattern()))
          .append('}');
    }
    System.out.print(out.append("\n]\n"));
  }

  private static String quote(String text) {
    return '"' + text.replace("\\", "\\\\").replace("\"", "\\\"") + '"';
  }
}
