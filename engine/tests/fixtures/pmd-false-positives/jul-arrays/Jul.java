import java.util.logging.Level;
import java.util.logging.Logger;
class Jul {
  private static final Logger LOGGER = Logger.getLogger("x");
  String name;
  String computeId() { return ""; }
  void handle(String referer, String redirect) {
    LOGGER.log(Level.FINE, "from {0} to {1}", new Object[] {referer, redirect});
    LOGGER.log(Level.FINE, "from {0} {1} {2}", new Object[] {referer, this, name, 3});
    LOGGER.log(Level.FINE, "id {0}", new Object[] {computeId()});
    LOGGER.log(Level.FINE, "id {0}", new Object[] {referer + redirect});
    LOGGER.fine("x" + referer);
  }
}
