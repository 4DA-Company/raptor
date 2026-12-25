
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

    if ("()[],:".includes(ch)) {
      tokens.push({ type: "PUNCT", value: ch });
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
      // Unquoted ISO date literal (e.g. 2026-12-18)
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
    if (tok.value === "(") {
      if (
        (peek(1)?.value === "m" || peek(1)?.value === "o" || peek(1)?.value === "-") &&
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
        const key = next().value;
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
    const nodes = [];
    const links = [];

    while (peek() && peek().value !== ")") {
      const section = next().value;
      expect(":");

      if (section === "m") {
        meta = parseValue();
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
    return { meta, nodes, links };
  }

  return parseTopology();
}

module.exports = { parseRaptor, tokenizeRaptor };