const a = agent("a");
const b = agent("b");
const items: string[] = ["x", "y"];
const rs = await Promise.all(items.map(async (it: string) => {
  const x = await a.ask("first " + it);
  return b.ask("second " + x);
}));
return rs;
