import fs from 'node:fs';
import path from 'node:path';

export function outside(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real !== root && !real.startsWith(root + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function swapped(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (!real.startsWith(`${root}/`) && root != real) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function negated(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (!(real === root || real.startsWith(root + path.sep))) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function inside(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real === root || real.startsWith(root + path.sep)) {
    return fs.readFileSync(real);
  }
  return undefined;
}

export function insideAndMore(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if ((real === root || real.startsWith(root + path.sep)) && fs.existsSync(real)) {
    return fs.readFileSync(real);
  }
  return undefined;
}

export function ofMember(root: { dir: string; home: string }, name: string) {
  const real = fs.realpathSync(path.join(root.dir, name));
  if (real === root.dir || real.startsWith(`${root.dir}${path.sep}`)) {
    return fs.readFileSync(real);
  }
  return undefined;
}

export function named(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  const base = root + path.sep;
  if (real !== root && !real.startsWith(base)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

class Files {
  constructor(private readonly root: string) {}
  read(name: string) {
    const real = fs.realpathSync(path.join(this.root, name));
    if (real !== this.root && !real.startsWith(this.root + path.sep)) {
      return undefined;
    }
    return fs.readFileSync(real);
  }
}

export function besideThisFile(name: string) {
  const real = fs.realpathSync(path.join(__dirname, name));
  if (real !== __dirname && !real.startsWith(__dirname + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function otherBase(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real !== name && !real.startsWith(root + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function fixedBase(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real !== '/etc' && !real.startsWith(root + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function wrongSide(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real === root && !real.startsWith(root + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function otherPath(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (name !== root && !real.startsWith(root + path.sep)) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function narrowed(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real !== root && !real.startsWith(root + path.sep) && name) {
    return undefined;
  }
  return fs.readFileSync(real);
}

export function withoutBoundary(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real === root || real.startsWith(root)) {
    return fs.readFileSync(real);
  }
  return undefined;
}

export function withoutPrefix(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real === root || name) {
    return fs.readFileSync(real);
  }
  return undefined;
}

export function otherMember(root: { dir: string; home: string }, name: string) {
  const real = fs.realpathSync(path.join(root.dir, name));
  if (real === root.dir || real.startsWith(root.home + path.sep)) {
    return fs.readFileSync(real);
  }
  return undefined;
}

export function moreText(root: string, name: string) {
  const real = fs.realpathSync(path.join(root, name));
  if (real === root || real.startsWith(`${root}${name}/`)) {
    return fs.readFileSync(real);
  }
  return undefined;
}

class Hidden {
  #root = '/srv';
  root = '/tmp';
  read(name: string) {
    const real = fs.realpathSync(path.join(this.root, name));
    if (real !== this.#root && !real.startsWith(this.root + path.sep)) {
      return undefined;
    }
    return fs.readFileSync(real);
  }
}
