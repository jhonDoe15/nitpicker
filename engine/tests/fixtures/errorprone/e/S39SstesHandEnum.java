import java.util.concurrent.TimeUnit;

public class S39SstesHandEnum {
  void log(String s) {}

  void libraryEnum(TimeUnit unit) {
    switch (unit) {
      case SECONDS:
        log("s");
        break;
      default:
        break;
    }
  }
}
