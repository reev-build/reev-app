const w = agent("w");
const first = await w.ask("go");
if (first) {
  await w.ask("yes arm");
}
await w.ask("after");
return "done";
