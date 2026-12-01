import android.util.Log;

public class Tags {
  private static final String SHORT = "short";
  private static final String LONG = "this tag is much longer than 23";
  private static final String MULTIBYTE = "ééééééééééééé";
  private static final String FIELD_TAG = AVeryLongClassNameThatExceedsTheLimit.class.getSimpleName();
  private static String loose = "this tag is much longer than 23 chars";

  void literals() {
    Log.isLoggable("short", 2);
    Log.isLoggable("this tag is much longer than 23", 2);
    Log.isLoggable("12345678901234567890123", 2);
    Log.isLoggable("123456789012345678901234", 2);
    Log.isLoggable("ééééééééééé", 2);
    Log.isLoggable("ééééééééééééé", 2);
    Log.isLoggable(SHORT + "x", 2);
    Log.isLoggable(SHORT + "this tag is much longer than 23", 2);
    Log.isLoggable(LONG, 2);
    Log.isLoggable(MULTIBYTE, 2);
    Log.isLoggable(Tags.LONG, 2);
  }

  void names(String dynamic) {
    Log.isLoggable(dynamic, 2);
    Log.isLoggable(loose, 2);
    final String local = "this tag is much longer than 23 chars";
    Log.isLoggable(local, 2);
    String notFinal = "this tag is much longer than 23 chars";
    Log.isLoggable(notFinal, 2);
  }

  void simpleNames(final String parameter) {
    final String tag = AVeryLongClassNameThatExceedsTheLimit.class.getSimpleName();
    Log.isLoggable(tag, 2);
    Log.isLoggable(AVeryLongClassNameThatExceedsTheLimit.class.getSimpleName(), 2);
    Log.isLoggable(Tags.class.getSimpleName(), 2);
    Log.isLoggable(Tags.class.getName(), 2);
    Log.isLoggable(FIELD_TAG, 2);
    Log.isLoggable(parameter, 2);
    String loose = AVeryLongClassNameThatExceedsTheLimit.class.getSimpleName();
    Log.isLoggable(loose, 2);
    final String shortTag = Tags.class.getSimpleName();
    Log.isLoggable(shortTag, 2);
    Log.isLoggable(Tags.AVeryLongClassNameThatExceedsTheLimit.class.getSimpleName(), 2);
    Log.isLoggable(String.class.getSimpleName(), 2);
  }

  void other(Log log) {
    log.isLoggable(2);
  }

  @SuppressWarnings("IsLoggableTagLength")
  void suppressed() {
    Log.isLoggable("this tag is much longer than 23", 2);
  }

  class Inner {
    void inside() {
      final String tag = AVeryLongClassNameThatExceedsTheLimit.class.getSimpleName();
      Log.isLoggable(tag, 2);
      Log.isLoggable(FIELD_TAG, 2);
    }
  }

  static class AVeryLongClassNameThatExceedsTheLimit {}
}
