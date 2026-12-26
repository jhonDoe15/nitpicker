package yard;

import com.baomidou.mybatisplus.annotation.TableName;
import java.time.LocalDateTime;

@TableName("repair")
public class Repair {
    private LocalDateTime madeAt = LocalDateTime.now();

    public LocalDateTime getMadeAt() {
        return madeAt;
    }
}
