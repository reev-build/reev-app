// Evaluates en-US.ts (+ request-security messages) and dumps flat JSON. usage: node dump_en.js <ui/src> <out.json>
const fs=require('fs'),path=require('path');
const src=process.argv[2];
let t=fs.readFileSync(path.join(src,'i18n/locales/en-US.ts'),'utf8');
let m=fs.readFileSync(path.join(src,'request-security-edition/messages.ts'),'utf8');
m=m.replace(/export const (\w+)/g,'exports.$1');
const ex={};new Function('exports',m)(ex);
t=t.replace(/^import .*$/m,'').replace(/const enUS: Record<string, string> =/,'const enUS =').replace('export default enUS;','module.exports=enUS;').replace('...requestSecurityMessagesEnUS','...M');
const mod={exports:{}};new Function('module','M',t)(mod,ex.requestSecurityMessagesEnUS);
fs.writeFileSync(process.argv[3],JSON.stringify(mod.exports,null,1));
console.log(Object.keys(mod.exports).length,'keys');
