function tokenizeRaptor(src) {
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

function parseRaptor(src) {
  const tokens = tokenizeRaptor(src);
  let pos = 0;

  const peek = (offset = 0) => tokens[pos + offset];
  const next = () => tokens[pos++];
  const expect = (value) => {
    const tok = next();
    if (!tok || tok.value !== value) {
      throw new SyntaxError(`Expected "${value}", got ${tok ? `"${tok.value}"` : "EOF"}`);
    }
    return tok;
  };

  const normalizeKey = (tok) => {
    if (tok.value === "t") return "true";
    if (tok.value === "f") return "false";
    return String(tok.value);
  };

  function parseObjectBlock() {
    expect("{");
    const obj = {};
    while (peek() && peek().value !== "}") {
      const key = String(next().value);
      expect(":");
      obj[key] = parseValue();
      if (peek()?.value === ",") next();
    }
    expect("}");
    return obj;
  }

  function parseValue() {
    const tok = peek();
    if (!tok) throw new SyntaxError("Unexpected EOF while parsing value.");

    if (tok.type === "NUMBER" || tok.type === "STRING") {
      return next().value;
    }
    if (tok.type === "IDENT") {
      const v = next().value;
      if (v === "t" || v === "true") return true;
      if (v === "f" || v === "false") return false;
      if (v === "null") return null;
      return v;
    }
    if (tok.value === "[") {
      next();
      const arr = [];
      while (peek() && peek().value !== "]") {
        arr.push(parseValue());
        if (peek()?.value === ",") next();
      }
      expect("]");
      return arr;
    }
    if (tok.value === "{") {
      return parseObjectBlock();
    }
    if (tok.value === "(") {
      if (
        ["m", "i", "c", "o", "-"].includes(peek(1)?.value) &&
        peek(2)?.value === ":"
      ) {
        return parseTopology();
      }
      return parseDataBlock();
    }

    throw new SyntaxError(`Unexpected token "${tok.value}"`);
  }

  function parseDataBlock() {
    expect("(");
    if (peek()?.value === ")") {
      next();
      return {};
    }

    if (peek(1)?.value === ":") {
      const obj = {};
      while (peek() && peek().value !== ")") {
        const key = String(next().value);
        expect(":");
        obj[key] = parseValue();
        if (peek()?.value === ",") next();
      }
      expect(")");
      return obj;
    }

    const items = [];
    while (peek() && peek().value !== ")") {
      items.push(parseValue());
      if (peek()?.value === ",") next();
    }
    expect(")");
    return items.length === 1 ? items[0] : items;
  }

  function parseNode() {
    expect("(");
    const id = next().value;
    expect(",");
    const type = next().value;
    let data = {};
    if (peek()?.value === ",") {
      next();
      data = parseValue();
    }
    expect(")");
    return { id, type, data };
  }

  function parseLink() {
    expect("(");
    const source = next().value;
    expect(",");

    let link;
    if (peek()?.value === "(") {
      next();
      const route = {};
      while (peek() && peek().value !== ")") {
        const keyTok = next();
        expect(":");
        const target = next().value;
        route[normalizeKey(keyTok)] = target;
        if (peek()?.value === ",") next();
      }
      expect(")");
      link = { source, route };
    } else {
      const target = next().value;
      link = { source, target };
    }

    expect(")");
    return link;
  }

  function parseTopology() {
    expect("(");
    let meta = {};
    let interfaces = [];
    let contracts = {};
    const nodes = [];
    const links = [];

    while (peek() && peek().value !== ")") {
      const section = next().value;
      expect(":");

      if (section === "m") {
        meta = parseValue();
      } else if (section === "i") {
        interfaces = parseValue();
      } else if (section === "c") {
        contracts = parseDataBlock();
      } else if (section === "o" || section === "-") {
        expect("[");
        while (peek() && peek().value !== "]") {
          if (section === "o") nodes.push(parseNode());
          else links.push(parseLink());
          if (peek()?.value === ",") next();
        }
        expect("]");
      } else {
        throw new SyntaxError(`Unknown Raptor section "${section}:"`);
      }

      if (peek()?.value === ",") next();
    }

    expect(")");
    return { meta, interfaces, contracts, nodes, links };
  }

  return parseTopology();
}

function getContractForType(contracts, type) {
  if (!contracts) return null;
  const key = String(type);
  return contracts[key] ?? contracts["*"] ?? null;
}

function canConnect(sourceType, targetType, contracts) {
  if (!contracts || Object.keys(contracts).length === 0) return { ok: true };
  const srcContract = getContractForType(contracts, sourceType);
  const dstContract = getContractForType(contracts, targetType);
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

function validateContracts(topology) {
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

      const check = canConnect(srcNode.type, dstNode.type, contracts);
      if (!check.ok) {
        errors.push(`Link ${link.source} -> ${targetId}: ${check.reason}`);
      }
    }
  }

  return { valid: errors.length === 0, errors };
}

module.exports = { parseRaptor, tokenizeRaptor, canConnect, validateContracts };