const { RaptorParser } = require("./raptor");
const fs = require('fs')

class AppRaptorParser extends RaptorParser {
  onStates(states) {
    return {
      ...states,
      "0": ["step","2", "delta"],
      "1": ["limit","t"]
    };
  }
}

const parser = new AppRaptorParser();

const src = fs.readFileSync('./hello.rp', {encoding: 'utf-8'})
const topology = parser.parse(src);

console.log(JSON.stringify(topology))