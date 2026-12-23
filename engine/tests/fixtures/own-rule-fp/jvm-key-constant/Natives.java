class Natives {
  private static final String JVM_KEY = "sun.security.jgss.native";
  private static final String OWN_KEY = "shop.native";

  boolean jvm() {
    return Boolean.getBoolean(JVM_KEY);
  }

  boolean own() {
    return Boolean.getBoolean(OWN_KEY);
  }
}
