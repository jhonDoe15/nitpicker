declare const Panel: (props: object) => null;

export class ByName {
  private byCast = 1;
  read(name: string): unknown {
    return (this as any)[name];
  }
}

export class ByBuiltName {
  private onOpen(): void {}
  fire(event: string): void {
    (this as unknown as Record<string, () => void>)[`on${event}`]?.();
  }
}

export class ByHeldName {
  private byHeld = 1;
  read(names: string[]): unknown[] {
    const self = this as any;
    return names.map(function (name) {
      return self[name];
    });
  }
}

export class Spread {
  private spread = 1;
  copy(): object {
    return { ...(this as any) };
  }
}

export class Keys {
  private keyed = 1;
  names(): string[] {
    return Object.keys(this as any);
  }
}

export class Looped {
  private looped = 1;
  names(): string[] {
    const found: string[] = [];
    for (const name in this) found.push(name);
    return found;
  }
}

export class Rendered {
  private rendered = 1;
  render() {
    return <Panel {...this} />;
  }
}

export class Typed {
  private typed = 1;
  private either = 1;
  private idle = 1;
  first?: Typed['typed'];
  second?: Typed['typed' | 'either'];
}

export class Taken {
  private taken = 1;
  private other = 1;
  read(name: string): unknown {
    const { taken } = this as any;
    return taken;
  }
}

export class Fixed {
  private fixed = 1;
  private free = 1;
  read(): unknown {
    return (this as any)['fixed'];
  }
}
