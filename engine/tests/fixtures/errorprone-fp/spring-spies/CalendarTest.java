package fp;

import static org.mockito.Mockito.doReturn;

import org.mockito.Mock;
import org.springframework.boot.test.mock.mockito.MockBean;
import org.springframework.boot.test.mock.mockito.SpyBean;
import org.springframework.test.context.bean.override.mockito.MockitoBean;
import org.springframework.test.context.bean.override.mockito.MockitoSpyBean;

class Calendar {
  boolean isPaused() {
    return false;
  }
}

class CalendarTest {
  @SpyBean Calendar legacySpy;
  @MockitoSpyBean Calendar spy;
  @MockBean Calendar legacyMock;
  @MockitoBean Calendar mockBean;
  @Mock Calendar mock;

  void stubs() {
    doReturn(false).when(legacySpy).isPaused();
    doReturn(false).when(this.spy).isPaused();
    doReturn(false).when(legacyMock).isPaused();
    doReturn(false).when(mockBean).isPaused();
    doReturn(false).when(mock).isPaused();
  }
}
