package checked;

import org.springframework.data.jpa.repository.JpaRepository;

interface Vouchers extends JpaRepository<Voucher, Long> {}
