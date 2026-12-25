/**
 * Abstract base class for all executable pipes.
 * Subclasses must implement `apply({ data, state })`.
 */
class Pipe {
  /**
   * @param {any} [initData={}] Initialization data from the topology node.
   */
  constructor(initData = {}) {
    if (new.target === Pipe) {
      throw new TypeError("Pipe is abstract and cannot be instantiated directly.");
    }
    this.initData = initData;
  }

  /**
   * Processes an incoming packet and returns the next `{ data, state }`.
   *
   * @param {{ data: any, state: any }} packet
   * @returns {{ data: any, state: any }}
   */
  apply({ data, state }) {
    throw new Error(`apply({ data, state }) must be implemented by subclass ${this.constructor.name}.`);
  }
}

/**
 * Abstract execution engine for pipe-and-route topologies.
 * Subclasses must implement `buildPipe(type, data)` returning a `Pipe` instance.
 */
class Basic {
  /**
   * @param {{
   *   nodes: Array<{ id: number|string, type: number|string, data?: any }>,
   *   links: Array<{ source: number|string, target?: number|string, route?: Record<string, number|string> }>
   * }} topology
   */
  constructor(topology) {
    this.topology = topology;
    this.meta = topology.meta ?? {};
    this.pipes = new Map();
    this.linksBySource = new Map();

    // Instantiate concrete Pipe subclasses via the virtual factory method
    for (const node of topology.nodes ?? []) {
      const pipe = this.buildPipe(node.type, node.data);

      if (!(pipe instanceof Pipe)) {
        throw new TypeError(
          `buildPipe(${node.type}) must return an instance of Pipe.`
        );
      }

      this.pipes.set(node.id, pipe);
    }

    // Index outgoing links by source node ID
    for (const link of topology.links ?? []) {
      if (!this.linksBySource.has(link.source)) {
        this.linksBySource.set(link.source, []);
      }
      this.linksBySource.get(link.source).push(link);
    }
  }

  /**
   * Virtual factory method — must be overridden by subclasses.
   *
   * @param {number|string} type
   * @param {any} data
   * @returns {Pipe}
   */
  buildPipe(type, data) {
    throw new Error(`buildPipe(type, data) must be implemented by subclass ${this.constructor.name}.`);
  }

  /**
   * Resolves the next node ID(s) from `sourceId` based on the pipe's returned `state`.
   *
   * @param {number|string} sourceId
   * @param {any} state
   * @returns {Array<number|string>}
   */
  resolveNext(sourceId, state) {
    const outgoing = this.linksBySource.get(sourceId) ?? [];
    const nextNodes = [];

    for (const link of outgoing) {
      if (link.target !== undefined) {
        nextNodes.push(link.target);
      } else if (link.route) {
        const next =
          state !== undefined && state !== null && Object.hasOwn(link.route, state)
            ? link.route[state]
            : link.route.true;

        if (next !== undefined) {
          nextNodes.push(next);
        }
      }
    }

    return nextNodes;
  }

  /**
   * Executes the topology starting at `startId`.
   * Returns the `{ data, state }` produced by the last terminal node reached.
   *
   * @param {number|string} startId
   * @param {any} [initialData={}]
   * @param {any} [initialState=undefined]
   * @returns {{ data: any, state: any }}
   */
  run(startId, initialData = {}, initialState = undefined) {
    const queue = [{ nodeId: startId, packet: { data: initialData, state: initialState } }];
    let lastResult = { data: initialData, state: initialState };

    while (queue.length > 0) {
      const { nodeId, packet } = queue.shift();
      const pipe = this.pipes.get(nodeId);

      if (!pipe) {
        throw new Error(`No Pipe instance found for node ID "${nodeId}".`);
      }

      const result = pipe.apply(packet);
      lastResult = result;

      const nextNodes = this.resolveNext(nodeId, result?.state);
      for (const nextId of nextNodes) {
        queue.push({
          nodeId: nextId,
          packet: { data: result?.data, state: result?.state },
        });
      }
    }

    return lastResult;
  }
}

module.exports = { 
    Basic, 
    Pipe}