class Natives {
  private static final String JVM_KEY = "sun.security.jgss.native";
  private static final String OWN_KEY = "shop.native";

  boolean jvm() {
    return Boolean.getBoolean(JVM_KEY);
  }

  String parameter(String JVM_KEY) {
    return System.getProperty(JVM_KEY);
  }

  String local() {
    String JVM_KEY = "shop.mode";
    return System.getProperty(JVM_KEY);
  }

  static class Shop {
    private static final String JVM_KEY = "shop.url";

    String url() {
      return System.getProperty(JVM_KEY);
    }
  }

  boolean own() {
    return Boolean.getBoolean(OWN_KEY);
  }
}
