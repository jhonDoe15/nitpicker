package billing;
import java.math.BigDecimal;
import java.math.RoundingMode;
class Invoice {
  private static BigDecimal rounded(BigDecimal amount) {
    return amount.setScale(2, RoundingMode.HALF_UP);
  }
}
