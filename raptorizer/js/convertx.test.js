const { parseRaptor } = require('./raptorx');

const path = process.argv[2];
const source = require('fs').readFileSync(path || './linear.rp', {encoding: 'utf-8'})

const topology = parseRaptor(source);
console.log(JSON.stringify(topology))