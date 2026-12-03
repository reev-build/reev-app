const w = agent("w");
const first = await w.ask("go");
if (first) {
  const a = await w.ask("one");
  await w.ask("two " + a);
}
return "done";
