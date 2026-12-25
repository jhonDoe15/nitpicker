package office;

import com.baomidou.mybatisplus.core.mapper.BaseMapper;
import java.time.LocalDateTime;
import java.util.List;
import org.apache.ibatis.annotations.Mapper;
import org.apache.ibatis.annotations.Param;
import org.apache.ibatis.annotations.Select;

@Mapper
public interface RefundMapper extends BaseMapper<Refund> {
    @Select("select * from refund where sent_at >= #{from} and sent_at <= #{to}")
    List<Refund> inside(@Param("from") LocalDateTime start, @Param("to") LocalDateTime end);

    @Select("select * from refund where sent_at >= #{from} and sent_at < #{to}")
    List<Refund> before(@Param("from") LocalDateTime start, @Param("to") LocalDateTime end);
}
