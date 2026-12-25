const { RaptorParser } = require('./raptor');

const src = `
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
`;

// 1. Base strictly-numeric parse
console.log('\n=== 1. Base RaptorParser (Strictly Numeric IR) ===');
const baseParser = new RaptorParser();
const raw = baseParser.parse(src);
console.log('meta:', raw.meta);
console.log('node 5:', raw.nodes.find((n) => n.id === 5));
console.log('branch link:', raw.links.find((l) => Array.isArray(l.route)));

// 2. Subclass with app-level labels via virtual hooks
console.log('\n=== 2. AppRaptorParser (Virtual Hooks) ===');
class AppRaptorParser extends RaptorParser {
  onStates(states) {
    return {
      ...states,
      '0': ['step', 'delta'],
      '1': ['limit']
    };
  }

  onNode(node) {
    const names = { 100: 'Input', 200: 'Step', 300: 'Counter', 500: 'Format', 600: 'Output' };
    return {
      ...node,
      label: `${names[node.type] || 'Pipe'} ${node.id}`
    };
  }
}

const appParser = new AppRaptorParser();
const enriched = appParser.parse(src);
console.log('meta.states:', enriched.meta.states);
console.log('node 5:', enriched.nodes.find((n) => n.id === 5));

// 3. Contract validation checks
console.log('\n=== 3. Contract Verification ===');
console.log('Full topology:', appParser.validateContracts(enriched));
console.log('500 -> 600:', appParser.canConnect(500, 600, enriched.contracts));
console.log('600 -> 500:', appParser.canConnect(600, 500, enriched.contracts));
console.log('');