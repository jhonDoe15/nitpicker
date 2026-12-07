package fixtures.checkstyle;

/** Café in a comment. */
final class Encoding {
  private static final String TEXT = "café";
  private int caféX;
  private int sur1 = 1; // í €
  private String s2 = "í €í°€"; private int after2;
  private String s3 = "í A"; private int after3;
  private String s4 = "í Ã©"; private int after4;
  private String s5 = "Ã(ðŸ˜í¿¿"; private int after5;
}
