package yard;

import com.querydsl.core.types.dsl.DateTimePath;
import com.querydsl.core.types.dsl.EntityPathBase;
import java.time.LocalDateTime;

public class QCleaning extends EntityPathBase<Cleaning> {
    public static final QCleaning cleaning = new QCleaning();
    public final DateTimePath<LocalDateTime> doneAt = createDateTime("doneAt", LocalDateTime.class);
}
