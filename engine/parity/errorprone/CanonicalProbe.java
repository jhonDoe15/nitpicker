import java.io.PrintStream;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.text.Normalizer;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.TreeMap;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;

/**
 * Data and cases for the engine's model of how {@code Pattern.CANON_EQ} rewrites a pattern
 * (engine/src/java/errorprone/regex/canonical), observed through what {@code Pattern.compile} prints.
 *
 * <ul>
 *   <li>{@code table}: one line per non-ASCII BMP code point that is not a plain base character: hex code point,
 *       kind, canonical combining class, canonical decomposition and the pair it composes from. Needs
 *       {@code --add-exports java.base/jdk.internal.icu.lang=ALL-UNNAMED}.
 *   <li>{@code merge <file>@<jdk> ...}: the tables of several JDKs as one, each line with the first and last JDK it
 *       holds for (canonical/canonical.tsv).
 *   <li>{@code gen <seed> <count> [tokens]}: random patterns with non-ASCII text and CANON_EQ, in the input format of
 *       {@code RegexProbe check}. tests/expected/regex-canonical-cases.tsv is {@code gen 20 3000 8} and
 *       {@code gen 21 1000 16} checked on JDK 21 (the same on JDK 21 to 27), without the lines that hold an {@code x}
 *       character or are over 2000 characters long.
 * </ul>
 *
 * <p>Kinds: {@code m} a nonspacing mark, which joins the character before it; {@code n} a character that no mark
 * joins; {@code x} a character the model does not handle (it joins, composes as a second character or changes how
 * the characters around it group without being a nonspacing mark, or is a spacing or enclosing mark); {@code b} a
 * base character with a decomposition or pair.
 */
public class CanonicalProbe {

  private static final String[] TOKENS = {"a", "e", "o", "c", "A", "x", "\u00e9", "\u00c5", "\u212b", "\u1e09",
      "\u0344", "\u00df", "\u0101", "\u2126", "\u01a1", "\u1ea1", "\u0301", "\u0300", "\u0302", "\u0327", "\u0323",
      "\u031b", "\u0315", "\u034f", "\u05b0", "\u0308", "\u00a0", "\u00ad", "\u2028", "\u0001", "(", ")", "[", "]",
      "[^", "\\", "\\\\", "\\Q", "\\E", "|", "*", "+", "?", "*?", "{2}", "{1,3}", ".", "-", "&&", "(?<=", "(?<!",
      "(?:", "(?=", "(?>", "(?x)", "#", " ", "\\p{L}", "\\X", "\\u00e9", "\\x{e9}", "^", "$"};

  private static final int[] FLAGS = {128, 128, 128, 130, 132, 192, 384, 129, 136, 160};

  private static Method combiningClass;

  static int ccc(int cp) throws ReflectiveOperationException {
    if (combiningClass == null) {
      combiningClass = Class.forName("jdk.internal.icu.lang.UCharacter").getMethod("getCombiningClass", int.class);
    }
    return (Integer) combiningClass.invoke(null, cp);
  }

  static String shown(String pattern) {
    try {
      Pattern.compile(pattern + "(", Pattern.CANON_EQ);
      return "";
    } catch (PatternSyntaxException e) {
      String[] lines = e.getMessage().split("\n", -1);
      return lines.length > 1 ? lines[1] : "";
    }
  }

  static String hex(String text) {
    List<String> points = new ArrayList<>();
    text.codePoints().forEach(cp -> points.add(Integer.toHexString(cp)));
    return String.join(" ", points);
  }

  static boolean hangul(int cp) {
    return cp >= 0x1100 && cp <= 0x11ff || cp >= 0xa960 && cp <= 0xa97f || cp >= 0xd7b0 && cp <= 0xd7ff
        || cp >= 0xac00 && cp <= 0xd7a3;
  }

  static void table(PrintStream out) throws ReflectiveOperationException {
    Set<Integer> seconds = new HashSet<>();
    Map<Integer, String> pairs = new TreeMap<>();
    for (int cp = 0x80; cp < 0x10000; cp++) {
      String self = new String(Character.toChars(cp));
      String decomposed = Normalizer.normalize(self, Normalizer.Form.NFD);
      if (decomposed.equals(self) || !Normalizer.normalize(decomposed, Normalizer.Form.NFC).equals(self)) {
        continue;
      }
      int last = decomposed.codePointBefore(decomposed.length());
      String first = Normalizer.normalize(decomposed.substring(0, decomposed.length() - Character.charCount(last)),
          Normalizer.Form.NFC);
      seconds.add(last);
      if (first.codePointCount(0, first.length()) != 1
          || !Normalizer.normalize(first + Character.toString(last), Normalizer.Form.NFC).equals(self)) {
        System.err.println("no pair for " + Integer.toHexString(cp));
        continue;
      }
      pairs.put(cp, hex(first) + " " + Integer.toHexString(last));
    }
    Map<Integer, String> kinds = new LinkedHashMap<>();
    for (int cp = 0x80; cp < 0x10000; cp++) {
      if (cp >= 0xd800 && cp < 0xe000) {
        continue;
      }
      String self = new String(Character.toChars(cp));
      int type = Character.getType(cp);
      boolean joins = shown("a" + self).startsWith("(?:");
      boolean base = shown(self + "\u0301").contains("(?:");
      boolean plain = base == shown("x" + self + "\u0301").contains("(?:")
          && shown(self + "a\u0301").endsWith("(?:a\u0301|\u00e1)(")
          && (type == Character.NON_SPACING_MARK || shown("a\u0301" + self + "b").startsWith("(?:a\u0301|\u00e1)"));
      String kind = type == Character.NON_SPACING_MARK && joins ? "m"
          : joins || !plain || hangul(cp) || seconds.contains(cp) || type == Character.COMBINING_SPACING_MARK
              || type == Character.ENCLOSING_MARK || ccc(cp) != 0 ? "x" : base ? "b" : "n";
      kinds.put(cp, kind);
    }
    for (Map.Entry<Integer, String> entry : kinds.entrySet()) {
      int cp = entry.getKey();
      String self = new String(Character.toChars(cp));
      String decomposed = Normalizer.normalize(self, Normalizer.Form.NFD);
      String kind = entry.getValue();
      if (decomposed.codePoints().anyMatch(part -> part >= 0x80 && "x".equals(kinds.get(part)))) {
        kind = "x";
      }
      String nfd = decomposed.equals(self) ? "" : hex(decomposed);
      String pair = pairs.getOrDefault(cp, "");
      if (kind.equals("b") && nfd.isEmpty() && pair.isEmpty() || hangul(cp)) {
        continue;
      }
      out.println(Integer.toHexString(cp) + "\t" + kind + "\t" + ccc(cp) + "\t" + nfd + "\t" + pair);
    }
  }

  static void merge(String[] arguments, PrintStream out) throws java.io.IOException {
    Map<String, int[]> spans = new LinkedHashMap<>();
    Map<Integer, List<String>> byPoint = new TreeMap<>();
    for (int at = 1; at < arguments.length; at++) {
      String[] entry = arguments[at].split("@");
      int jdk = Integer.parseInt(entry[1]);
      for (String line : Files.readAllLines(Path.of(entry[0]), StandardCharsets.UTF_8)) {
        int[] span = spans.get(line);
        if (span == null) {
          spans.put(line, new int[] {jdk, jdk});
          byPoint.computeIfAbsent(Integer.parseInt(line.split("\t")[0], 16), key -> new ArrayList<>()).add(line);
        } else {
          span[1] = jdk;
        }
      }
    }
    byPoint.values().forEach(lines -> lines.forEach(line -> {
      int[] span = spans.get(line);
      out.println(line + "\t" + span[0] + "\t" + span[1]);
    }));
  }

  /** A random BMP character that is a mark, has a decomposition, or is one no mark joins. */
  static String unusual(Random random) {
    while (true) {
      int cp = 0x80 + random.nextInt(0xff80);
      String self = new String(Character.toChars(cp));
      int type = Character.getType(cp);
      if (type == Character.SURROGATE || cp >= 0xac00 && cp <= 0xd7a3) {
        continue;
      }
      if (type == Character.NON_SPACING_MARK || type == Character.FORMAT || type == Character.CONTROL
          || !Normalizer.normalize(self, Normalizer.Form.NFD).equals(self)) {
        return self;
      }
    }
  }

  static void generate(long seed, int count, int tokens, PrintStream out) {
    Random random = new Random(seed);
    for (int line = 0; line < count; line++) {
      StringBuilder pattern = new StringBuilder();
      for (int token = 1 + random.nextInt(tokens); token > 0; token--) {
        pattern.append(random.nextInt(4) == 0 ? unusual(random) : TOKENS[random.nextInt(TOKENS.length)]);
      }
      out.println(RegexProbe.escape(pattern.toString()) + "\t" + FLAGS[random.nextInt(FLAGS.length)]);
    }
  }

  public static void main(String[] arguments) throws Exception {
    PrintStream out = new PrintStream(System.out, true, StandardCharsets.UTF_8);
    switch (arguments[0]) {
      case "table" -> table(out);
      case "merge" -> merge(arguments, out);
      default -> generate(Long.parseLong(arguments[1]), Integer.parseInt(arguments[2]),
          arguments.length > 3 ? Integer.parseInt(arguments[3]) : 8, out);
    }
  }
}
