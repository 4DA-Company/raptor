class RaptorParser {
  // ── Virtual Hooks (override in subclasses) ────────────────────────────────

  onMeta(meta, _context) {
    return meta;
  }

  onStates(states, _context) {
    return states;
  }

  onInterfaces(interfaces, _context) {
    return interfaces;
  }

  onContracts(contracts, _context) {
    return contracts;
  }

  onNode(node, _context) {
    return node;
  }

  onLink(link, _context) {
    return link;
  }

  onValidate(topology) {
    return this.validateContracts(topology);
  }

  // ── Public API ────────────────────────────────────────────────────────────

  parse(src) {
    this.tokens = this.tokenize(src);
    this.pos = 0;
    const topology = this.parseTopology();
    return this.onValidate(topology).valid ? topology : topology;
  }

  tokenize(src) {
    const tokens = [];
    let i = 0;

    while (i < src.length) {
      const ch = src[i];

      if (/\s/.test(ch)) { i++; continue; }
      if (ch === "#" || (ch === "/" && src[i + 1] === "/")) {
        while (i < src.length && src[i] !== "\n") i++;
        continue;
      }

      if ("()[]{},:".includes(ch)) {
        tokens.push({ type: "PUNCT", value: ch });
        i++;
        continue;
      }

      if (ch === "+" || ch === "*") {
        tokens.push({ type: "IDENT", value: ch });
        i++;
        continue;
      }

      if (ch === "-") {
        if (/[0-9]/.test(src[i + 1])) {
          let num = "-";
          i++;
          while (i < src.length && /[0-9.]/.test(src[i])) num += src[i++];
          tokens.push({ type: "NUMBER", value: Number(num) });
        } else {
          tokens.push({ type: "IDENT", value: "-" });
          i++;
        }
        continue;
      }

      if (ch === '"') {
        let str = "";
        i++;
        while (i < src.length && src[i] !== '"') {
          if (src[i] === "\\" && i + 1 < src.length) i++;
          str += src[i++];
        }
        if (src[i] !== '"') throw new SyntaxError("Unterminated string in Raptor source.");
        i++;
        tokens.push({ type: "STRING", value: str });
        continue;
      }

      if (/[0-9]/.test(ch)) {
        const dateMatch = src.slice(i).match(/^\d{4}-\d{2}-\d{2}\b/);
        if (dateMatch) {
          tokens.push({ type: "STRING", value: dateMatch[0] });
          i += dateMatch[0].length;
          continue;
        }

        let num = "";
        while (i < src.length && /[0-9.]/.test(src[i])) num += src[i++];
        tokens.push({ type: "NUMBER", value: Number(num) });
        continue;
      }

      if (/[A-Za-z_]/.test(ch)) {
        let id = "";
        while (i < src.length && /[A-Za-z0-9_]/.test(src[i])) id += src[i++];
        tokens.push({ type: "IDENT", value: id });
        continue;
      }

      throw new SyntaxError(`Unexpected character "${ch}" at index ${i}`);
    }

    return tokens;
  }

  // ── Token Helpers ─────────────────────────────────────────────────────────

  peek(offset = 0) {
    return this.tokens[this.pos + offset];
  }

  next() {
    return this.tokens[this.pos++];
  }

  expect(value) {
    const tok = this.next();
    if (!tok || tok.value !== value) {
      throw new SyntaxError(`Expected "${value}", got ${tok ? `"${tok.value}"` : "EOF"}`);
    }
    return tok;
  }

  normalizeKey(tok) {
    if (tok.value === "t") return "true";
    if (tok.value === "f") return "false";
    return String(tok.value);
  }

  // ── Recursive-Descent Grammar ─────────────────────────────────────────────

  parseObjectBlock() {
    this.expect("{");
    const obj = {};
    while (this.peek() && this.peek().value !== "}") {
      const key = String(this.next().value);
      this.expect(":");
      obj[key] = this.parseValue();
      if (this.peek()?.value === ",") this.next();
    }
    this.expect("}");
    return obj;
  }

  parseValue() {
    const tok = this.peek();
    if (!tok) throw new SyntaxError("Unexpected EOF while parsing value.");

    if (tok.type === "NUMBER" || tok.type === "STRING") {
      return this.next().value;
    }
    if (tok.type === "IDENT") {
      const v = this.next().value;
      if (v === "t" || v === "true") return true;
      if (v === "f" || v === "false") return false;
      if (v === "null") return null;
      return v;
    }
    if (tok.value === "[") {
      this.next();
      const arr = [];
      while (this.peek() && this.peek().value !== "]") {
        arr.push(this.parseValue());
        if (this.peek()?.value === ",") this.next();
      }
      this.expect("]");
      return arr;
    }
    if (tok.value === "{") {
      return this.parseObjectBlock();
    }
    if (tok.value === "(") {
      if (
        ["m", "i", "c", "o", "-"].includes(this.peek(1)?.value) &&
        this.peek(2)?.value === ":"
      ) {
        return this.parseTopology();
      }
      return this.parseDataBlock();
    }

    throw new SyntaxError(`Unexpected token "${tok.value}"`);
  }

  parseDataBlock() {
    this.expect("(");
    if (this.peek()?.value === ")") {
      this.next();
      return [];
    }

    // Named map (used by m: and c:)
    if (this.peek(1)?.value === ":") {
      const obj = {};
      while (this.peek() && this.peek().value !== ")") {
        const key = String(this.next().value);
        this.expect(":");
        obj[key] = this.parseValue();
        if (this.peek()?.value === ",") this.next();
      }
      this.expect(")");
      return obj;
    }

    // Positional tuple (always an array)
    const items = [];
    while (this.peek() && this.peek().value !== ")") {
      items.push(this.parseValue());
      if (this.peek()?.value === ",") this.next();
    }
    this.expect(")");
    return items;
  }

  parseNode() {
    this.expect("(");
    const id = this.next().value;
    this.expect(",");
    const type = this.next().value;
    let data = [];
    if (this.peek()?.value === ",") {
      this.next();
      data = this.parseValue();
    }
    this.expect(")");
    return { id, type, data };
  }

  parseLink() {
    this.expect("(");
    const source = this.next().value;
    this.expect(",");

    let link;
    if (this.peek()?.value === "(") {
      this.next();
      if (this.peek(1)?.value === ":") {
        const route = {};
        while (this.peek() && this.peek().value !== ")") {
          const keyTok = this.next();
          this.expect(":");
          const target = this.next().value;
          route[this.normalizeKey(keyTok)] = target;
          if (this.peek()?.value === ",") this.next();
        }
        this.expect(")");
        link = { source, route };
      } else {
        const route = [];
        while (this.peek() && this.peek().value !== ")") {
          route.push(this.next().value);
          if (this.peek()?.value === ",") this.next();
        }
        this.expect(")");
        link = { source, route };
      }
    } else {
      const target = this.next().value;
      link = { source, target };
    }

    this.expect(")");
    return link;
  }

  parseTopology() {
    this.expect("(");
    let meta = {};
    let interfaces = [];
    let contracts = {};
    const nodes = [];
    const links = [];

    while (this.peek() && this.peek().value !== ")") {
      const section = this.next().value;
      this.expect(":");

      if (section === "m") {
        meta = this.parseValue();
      } else if (section === "i") {
        interfaces = this.parseValue();
      } else if (section === "c") {
        const val = this.parseDataBlock();
        contracts = Array.isArray(val) && val.length === 0 ? {} : val;
      } else if (section === "o" || section === "-") {
        this.expect("[");
        while (this.peek() && this.peek().value !== "]") {
          if (section === "o") nodes.push(this.parseNode());
          else links.push(this.parseLink());
          if (this.peek()?.value === ",") this.next();
        }
        this.expect("]");
      } else {
        throw new SyntaxError(`Unknown Raptor section "${section}:"`);
      }

      if (this.peek()?.value === ",") this.next();
    }

    this.expect(")");

    // Build default positional state slots
    const defaultStates = meta.states && typeof meta.states === "object" ? { ...meta.states } : {};
    const maxSlots = nodes.reduce(
      (max, n) => Math.max(max, Array.isArray(n.data) ? n.data.length : 0),
      0
    );
    for (let s = 0; s < maxSlots; s++) {
      const key = String(s);
      if (!Array.isArray(defaultStates[key])) defaultStates[key] = [];
    }

    const context = { meta, interfaces, contracts, nodes, links };
    const mappedInterfaces = this.onInterfaces(interfaces, context);
    const mappedContracts = this.onContracts(contracts, context);
    const mappedNodes = nodes.map((n) => this.onNode(n, context));
    const mappedLinks = links.map((l) => this.onLink(l, context));
    const mappedMeta = this.onMeta({ ...meta, states: this.onStates(defaultStates, context) }, context);

    return {
      meta: mappedMeta,
      interfaces: mappedInterfaces,
      contracts: mappedContracts,
      nodes: mappedNodes,
      links: mappedLinks
    };
  }

  // ── Contract Validation ───────────────────────────────────────────────────

  getContractForType(contracts, type) {
    if (!contracts) return null;
    const key = String(type);
    return contracts[key] ?? contracts["*"] ?? null;
  }

  canConnect(sourceType, targetType, contracts) {
    if (!contracts || Object.keys(contracts).length === 0) return { ok: true };
    const srcContract = this.getContractForType(contracts, sourceType);
    const dstContract = this.getContractForType(contracts, targetType);
    if (!srcContract || !dstContract) return { ok: true };

    const image = Array.isArray(srcContract.x) ? srcContract.x : [];
    const domain = Array.isArray(dstContract["+"]) ? dstContract["+"] : [];

    const shared = image.filter((iface) => domain.includes(iface));
    if (shared.length > 0) {
      return { ok: true, interfaces: shared };
    }

    return {
      ok: false,
      reason: `Type ${sourceType} image [${image.join(", ")}] is incompatible with type ${targetType} domain [${domain.join(", ")}].`
    };
  }

  validateContracts(topology) {
    const nodesById = new Map((topology.nodes || []).map((n) => [String(n.id), n]));
    const contracts = topology.contracts || {};
    const errors = [];

    for (const link of topology.links || []) {
      const srcNode = nodesById.get(String(link.source));
      if (!srcNode) continue;

      const targets = link.target !== undefined
        ? [link.target]
        : Object.values(link.route || {});

      for (const targetId of targets) {
        const dstNode = nodesById.get(String(targetId));
        if (!dstNode) continue;

        const check = this.canConnect(srcNode.type, dstNode.type, contracts);
        if (!check.ok) {
          errors.push(`Link ${link.source} -> ${targetId}: ${check.reason}`);
        }
      }
    }

    return { valid: errors.length === 0, errors };
  }
}

module.exports = { RaptorParser };