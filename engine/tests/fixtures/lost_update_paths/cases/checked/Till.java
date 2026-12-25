package checked;

import org.springframework.stereotype.Service;

@Service
public class Till {
    private final Vouchers vouchers;

    Till(Vouchers vouchers) {
        this.vouchers = vouchers;
    }

    public void useOnceMore(Long id, int most) {
        Voucher voucher = vouchers.findById(id).orElseThrow();
        if (voucher.getUses() >= most) {
            throw new IllegalStateException("used up");
        }
        voucher.setUses(voucher.getUses() + 1); // reported
        vouchers.save(voucher);
    }

    public void count(Long id) {
        Voucher voucher = vouchers.findById(id).orElseThrow();
        voucher.setUses(voucher.getUses() + 1); // reported
        vouchers.save(voucher);
    }
}
