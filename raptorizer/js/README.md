# `raptor.js` — RaptorParser

A minimal, zero-dependency CommonJS parser and contract validator for the **Raptor** pipeline language.

`RaptorParser` parses strictly numeric, language-first Raptor topology definitions into structured in-memory graphs and validates every edge against explicit `domain (+)` and `image (x)` interface contracts. All domain-specific naming (human-readable state labels, interface names, route labels) is kept **out** of the core IR and injected cleanly via overridable virtual hooks in subclasses.

---

## Key Principles

* **Language First, JSON at the Edge:** Raptor source is the primary representation; JSON objects are produced strictly as the parsed output for UIs, LLMs, or external tooling.
* **Strictly Numeric & Positional:** Node parameters/states (`o:`) and branching link routes (`-:`) use positional tuples (`()`, `(1)`, `(0, 2)`) rather than hardcoded string keys.
* **Explicit Contracts:** Connections between pipe types are validated against `domain (+)` and `image (x)` interface sets before execution.
* **Subclass-Extensible:** Override only the virtual hooks your app or Profile Pack needs—leaving the core parser completely domain-agnostic.

---

## Raptor Syntax Overview

```text
(
  m: (version: 1.0, date: 2026-12-18),
  i: [0, 1],
  c: (
    500: { +: [0], x: [1] },
    600: { +: [1], x: [] },
    *:   { +: [0], x: [0] }
  ),
  o: [
    (1, 100, ()),
    (2, 200, (1)),
    (5, 300, (0, 2)),
    (10, 300, (1, 2)),
    (20, 500, ()),
    (30, 600, ())
  ],
  -: [
    (1, 2),
    (2, 5),
    (5, (10, 20)),
    (10, 5)
  ]
)