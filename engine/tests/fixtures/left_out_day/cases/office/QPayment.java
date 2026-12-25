package office;

import com.querydsl.core.types.dsl.DateTimePath;
import com.querydsl.core.types.dsl.EntityPathBase;
import java.time.LocalDateTime;

public class QPayment extends EntityPathBase<Payment> {
    public static final QPayment payment = new QPayment();
    public final DateTimePath<LocalDateTime> paidAt = createDateTime("paidAt", LocalDateTime.class);
    public final DateTimePath<LocalDateTime> dueAt = createDateTime("dueAt", LocalDateTime.class);
}
