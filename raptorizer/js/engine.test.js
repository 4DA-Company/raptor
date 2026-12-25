const {Basic, Pipe} = require('./engine')

class PassThroughPipe extends Pipe {
  apply({ data, state }) {
    return { data, state };
  }
}

class IncrementPipe extends Pipe {
  apply({ data, state }) {
    const step = this.initData.step ?? 1;
    return {
      data: { ...data, count: (data.count ?? 0) + step },
      state,
    };
  }
}

class BranchPipe extends Pipe {
  apply({ data }) {
    const delta = this.initData.delta ?? 0;
    const limit = this.initData.limit ?? 2;
    const nextCount = (data.count ?? 0) + delta;

    return {
      data: { ...data, count: nextCount },
      state: nextCount < limit ? 2 : true,
    };
  }
}

class TerminalPipe extends Pipe {
  apply({ data, state }) {
    return {
      data: { ...data, done: true },
      state,
    };
  }
}

class DemoEngine extends Basic {
  buildPipe(type, data = {}) {
    switch (type) {
      case 100: return new PassThroughPipe(data);
      case 200: return new IncrementPipe(data);
      case 300: return new BranchPipe(data);
      case 500: return new TerminalPipe(data);
      default:
        throw new Error(`Unknown pipe type: ${type}`);
    }
  }
}

const topology = {
  meta: { version: 1, date: '2026-12-18' },
  nodes: [
    { id: 1, type: 100, data: {} },
    { id: 2, type: 200, data: { step: 1 } },
    { id: 5, type: 300, data: { delta: 0, limit: 2 } },
    { id: 10, type: 300, data: { delta: 1, limit: 2 } },
    { id: 20, type: 500, data: {} },
  ],
  links: [
    { source: 1, target: 2 },
    { source: 2, target: 5 },
    { source: 5, route: { 2: 10, true: 20 } },
    { source: 10, target: 5 },
  ],
};

const engine = new DemoEngine(topology);
console.log(engine.run(1, { count: 0 }));
// Trace:
//   1  -> 2  (count: 0 -> 1)
//   2  -> 5  (count: 1 < 2 => state: 2 -> route to 10)
//   10 -> 5  (count: 1 -> 2)
//   5  -> 20 (count: 2 < 2 is false => state: true -> fallback route to 20)
// Output: { data: { count: 2, done: true }, state: true }