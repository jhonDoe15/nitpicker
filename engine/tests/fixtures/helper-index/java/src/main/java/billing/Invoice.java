package billing;
import java.math.BigDecimal;
import java.math.RoundingMode;
class Invoice {
  private static BigDecimal rounded(BigDecimal amount) {
    return amount.setScale(2, RoundingMode.HALF_UP);
  }
  BigDecimal total(BigDecimal price, BigDecimal quantity) {
    BigDecimal sum = price.multiply(quantity).setScale(2, RoundingMode.HALF_UP);
    return sum.setScale(3, RoundingMode.HALF_UP);
  }
}
