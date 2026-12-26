import { describe, expect, it } from 'vitest';
import { recipeProject } from '../source/test-support/recipe-project.mts';

const RULE = 'pmd/HttpWithoutTimeout';
const PATH = 'src/main/java/shop/Remote.java';

const BUILDER = `package shop;

import java.net.URI;
import java.net.http.HttpRequest;

public final class Remote {
  HttpRequest.Builder open(URI uri) {
    HttpRequest.Builder builder = HttpRequest.newBuilder(uri);
    return builder;
  }
}
`;

const APACHE = `package shop;

import org.apache.hc.client5.http.impl.classic.CloseableHttpClient;
import org.apache.hc.client5.http.impl.classic.HttpClients;

public final class Remote {
  CloseableHttpClient client() {
    return HttpClients.createDefault();
  }
}
`;

const UNTIMED = `package shop;

import java.net.URI;
import java.net.http.HttpRequest;

public final class Remote {
  HttpRequest plain(URI uri) {
    return HttpRequest.newBuilder(uri).build();
  }
}
`;

function run(path: string, text: string) {
  const { result, read } = recipeProject({ files: { [path]: text }, rule: RULE });
  return { notes: result.notes, errors: result.toolErrors, text: read(path) };
}

describe('httpWithoutTimeoutRecipe declines', () => {
  it('leaves a builder that is kept in a variable', () => {
    expect(run(PATH, BUILDER)).toEqual({
      notes: [
        `pmd/HttpWithoutTimeout in ${PATH}:8: left as is, the builder is kept in a variable that this fix does not follow`,
      ],
      errors: [],
      text: BUILDER,
    });
  });

  it('leaves an Apache client, whose deadline needs a request configuration', () => {
    expect(run(PATH, APACHE)).toEqual({
      notes: [
        `pmd/HttpWithoutTimeout in ${PATH}:8: left as is, an Apache client takes its deadline from a RequestConfig that this fix does not pick`,
      ],
      errors: [],
      text: APACHE,
    });
  });

  it('leaves test sources, where a test talks to a local fake', () => {
    const path = 'src/test/java/shop/RemoteTest.java';

    expect(run(path, UNTIMED)).toEqual({ notes: [], errors: [], text: UNTIMED });
  });
});

describe('httpWithoutTimeoutRecipe connections and builders', () => {
  it('leaves a connection opened outside a method', () => {
    const text = `package shop;

import java.net.HttpURLConnection;
import java.net.URL;

public final class Remote {
  static {
    URL url = null;
    HttpURLConnection connection = (HttpURLConnection) url.openConnection();
  }
}
`;

    expect(run(PATH, text)).toEqual({ notes: [], errors: [], text });
  });

  const inMethod = (header: string, lines: string[]) => `package shop;

import java.net.HttpURLConnection;
import java.net.URL;

public final class Remote {
  void open(URL url) {
    ${header} {
${lines.map((line) => `      ${line}\n`).join('')}    }
  }
}
`;
  const OPEN = 'HttpURLConnection c = (HttpURLConnection) url.openConnection();';

  it.each([
    'Object o = new Object()',
    'Object o = new Base<String>(name(url), 1)',
    'class Local extends Base implements Runnable',
    'record Local(int size)',
  ])('leaves a field in the body of %s', (header) => {
    const text = inMethod(header, [OPEN]);

    expect(run(PATH, text)).toEqual({ notes: [], errors: [], text });
  });

  it.each(['if (new Check(url).passes())', 'for (Object o : new Items(url))', 'try'])(
    'sets the timeouts of a connection inside %s',
    (header) => {
      expect(run(PATH, inMethod(header, [OPEN])).text).toBe(
        inMethod(header, [OPEN, 'c.setConnectTimeout(10_000);', 'c.setReadTimeout(10_000);']),
      );
    },
  );

  it('gives a finished JAX-RS builder both timeouts', () => {
    const text = `package shop;

import jakarta.ws.rs.client.ClientBuilder;

public final class Remote {
  Object client() {
    return ClientBuilder.newBuilder().build();
  }
}
`;
    const seconds = '(10, java.util.concurrent.TimeUnit.SECONDS)';

    expect(run(PATH, text).text).toBe(
      text.replace('newBuilder()', `newBuilder().connectTimeout${seconds}.readTimeout${seconds}`),
    );
  });
});

describe('httpWithoutTimeoutRecipe lookalikes', () => {
  it('leaves a builder of the same name that is not the one of the JDK', () => {
    const text = `package shop;

public final class Remote {
  Object open() {
    return HttpRequest.newBuilder().build();
  }
}
`;

    expect(run(PATH, text)).toEqual({ notes: [], errors: [], text });
  });
});

describe('httpWithoutTimeoutRecipe on unfinished source', () => {
  it('leaves a builder call whose parentheses never close', () => {
    const text = `${UNTIMED.slice(0, UNTIMED.indexOf('newBuilder('))}newBuilder(uri.build();\n`;
    expect(run(PATH, text).text).toBe(text);
  });
});
