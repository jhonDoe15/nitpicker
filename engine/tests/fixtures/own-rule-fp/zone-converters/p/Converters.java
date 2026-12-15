package p;

import jakarta.persistence.AttributeConverter;
import java.sql.Timestamp;
import java.time.Instant;
import java.time.LocalDateTime;
import java.time.ZoneId;
import java.util.Calendar;
import java.util.Date;
import java.util.GregorianCalendar;
import java.util.TimeZone;
import org.hibernate.type.descriptor.java.AbstractTypeDescriptor;

class StampDescriptor extends AbstractTypeDescriptor<LocalDateTime> {
  Timestamp toStamp(LocalDateTime value) {
    return Timestamp.from(value.atZone(ZoneId.systemDefault()).toInstant());
  }

  Calendar toCalendar(LocalDateTime value) {
    return GregorianCalendar.from(value.atZone(ZoneId.systemDefault()));
  }

  LocalDateTime fromLegacy(Date value) {
    return LocalDateTime.ofInstant(value.toInstant(), ZoneId.systemDefault());
  }
}

class StampConverter implements AttributeConverter<LocalDateTime, Date> {
  public Date convertToDatabaseColumn(LocalDateTime attribute) {
    return Date.from(attribute.atZone(ZoneId.systemDefault()).toInstant());
  }

  public LocalDateTime convertToEntityAttribute(Date dbData) {
    return LocalDateTime.ofInstant(dbData.toInstant(), TimeZone.getDefault().toZoneId());
  }
}

class Reminders {
  Instant at(LocalDateTime local) {
    return local.atZone(ZoneId.systemDefault()).toInstant();
  }

  Date legacy(LocalDateTime local) {
    return Date.from(local.atZone(ZoneId.systemDefault()).toInstant());
  }
}

class LegacyBridge implements AttributeConverter<LocalDateTime, Date> {
  public Date convertToDatabaseColumn(LocalDateTime attribute) {
    Runnable warm = new Runnable() { public void run() { TimeZone.getDefault(); } };
    return Date.from(attribute.atZone(ZoneId.systemDefault()).toInstant());
  }

  public LocalDateTime convertToEntityAttribute(Date dbData) {
    class Pinned { ZoneId zone() { return ZoneId.systemDefault(); } }
    return LocalDateTime.ofInstant(dbData.toInstant(), new Pinned().zone());
  }
}

class ClockText implements AttributeConverter<LocalDateTime, String> {
  public String convertToDatabaseColumn(LocalDateTime attribute) {
    return attribute.atZone(ZoneId.systemDefault()).toInstant().toString();
  }

  public LocalDateTime convertToEntityAttribute(String dbData) {
    return LocalDateTime.ofInstant(Instant.parse(dbData), ZoneId.systemDefault());
  }
}
